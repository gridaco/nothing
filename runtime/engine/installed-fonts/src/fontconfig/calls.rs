//! What this crate asks Fontconfig, as safe calls.

use std::{
    collections::HashSet,
    ffi::{CStr, CString, c_char, c_int, c_uint},
    marker::PhantomData,
    ptr::{self, NonNull},
    sync::{Mutex, MutexGuard, PoisonError},
};

/// This thread's turn to call Fontconfig. Every call needs one.
///
/// Fontconfig isn't safe with several threads before 2.13.93, and Ubuntu 22.04
/// has such a release. Newer ones could do without turns, but this way there is
/// only one case.
///
/// Turns only work among users of this crate. What else calls Fontconfig in the
/// same program, such as Skia, doesn't wait for one.
pub struct Turn {
    _only_one: MutexGuard<'static, ()>,
    /// Keeps it from being shared with a second thread, which would then call
    /// Fontconfig at the same time.
    _of_this_thread: PhantomData<*const ()>,
}

impl Turn {
    /// Waits until no other thread has it. A thread that has it must give it
    /// back before it asks again.
    pub fn wait() -> Self {
        static FONTCONFIG: Mutex<()> = Mutex::new(());
        Self {
            _only_one: FONTCONFIG.lock().unwrap_or_else(PoisonError::into_inner),
            _of_this_thread: PhantomData,
        }
    }
}

/// The rules and the fonts of a computer (`FcConfig`).
pub struct Config(NonNull<FcConfig>);

// SAFETY: a configuration isn't tied to a thread. Nobody outside of this crate
// has it, and whoever uses it here has the only turn. The program mustn't call
// an old Fontconfig in other ways at the same time, see `Turn`.
unsafe impl Send for Config {}
// SAFETY: as above.
unsafe impl Sync for Config {}

impl Config {
    /// Reads the rules and which fonts are installed now.
    pub fn load(_: &Turn) -> Option<Self> {
        // SAFETY: it's our turn. What the call returns belongs to us.
        NonNull::new(unsafe { FcInitLoadConfigAndFonts() }).map(Self)
    }

    /// Reads the rules and the folders with fonts from a single file.
    #[cfg(test)]
    pub fn from_file(file: &CStr, _: &Turn) -> Self {
        // SAFETY: it's our turn, and what the first call returns belongs to
        // us.
        unsafe {
            let config = made(FcConfigCreate());
            assert_ne!(FcConfigParseAndLoad(config.as_ptr(), file.as_ptr(), 1), 0);
            assert_ne!(FcConfigBuildFonts(config.as_ptr()), 0);
            Self(config)
        }
    }

    /// What stands before the paths of fonts. Mostly nothing.
    pub fn root(&self, _: &Turn) -> Vec<u8> {
        // SAFETY: it's our turn. The text is null or lives as long as the
        // configuration, and we copy it.
        unsafe {
            NonNull::new(FcConfigGetSysRoot(self.0.as_ptr()).cast_mut())
                .map(|root| CStr::from_ptr(root.as_ptr()).to_bytes().to_owned())
                .unwrap_or_default()
        }
    }

    /// The names of all families, each once, in the order of the fonts.
    pub fn families(&self, turn: &Turn) -> Vec<CString> {
        let mut families = Vec::new();
        let mut known = HashSet::new();
        for set in [SYSTEM, APPLICATION] {
            // SAFETY: it's our turn. The set is null or belongs to the
            // configuration, which doesn't change.
            let Some(set) = (unsafe { FcConfigGetFonts(self.0.as_ptr(), set).as_ref() }) else {
                continue;
            };
            for index in 0..set.count as usize {
                // SAFETY: the set has `count` patterns. They live as long as
                // it does and don't change.
                for family in unsafe { families_of(*set.patterns.add(index), turn) } {
                    if known.insert(family.name) {
                        families.push(family.name.to_owned());
                    }
                }
            }
        }
        families
    }

    /// Lets the rules add to a request, and then what every request has.
    pub fn complete(&self, request: &mut Pattern) {
        // SAFETY: the request shows that it's our turn, and nobody else uses
        // it.
        unsafe {
            FcConfigSubstitute(self.0.as_ptr(), request.raw.as_ptr(), FOR_REQUESTS);
            FcDefaultSubstitute(request.raw.as_ptr());
        }
    }

    /// The font that comes closest to a complete request, with what the rules
    /// change about it.
    pub fn best_match<'turn>(&self, request: &Pattern<'turn>) -> Option<Pattern<'turn>> {
        let mut result = MATCH;
        // SAFETY: the request shows that it's our turn. What the call returns
        // belongs to us.
        let found = unsafe { FcFontMatch(self.0.as_ptr(), request.raw.as_ptr(), &mut result) };
        Some(Pattern {
            raw: NonNull::new(found)?,
            turn: request.turn,
        })
    }
}

impl Drop for Config {
    fn drop(&mut self) {
        let _turn = Turn::wait();
        // SAFETY: it's our turn, and the configuration belongs to us.
        unsafe { FcConfigDestroy(self.0.as_ptr()) }
    }
}

/// What a font is like, or should be like (`FcPattern`), during one turn.
pub struct Pattern<'turn> {
    raw: NonNull<FcPattern>,
    turn: &'turn Turn,
}

/// A name in a pattern.
#[derive(Clone, Copy)]
pub struct Family<'a> {
    pub name: &'a CStr,
    /// Whether it only suggests itself.
    pub weak: bool,
}

impl<'turn> Pattern<'turn> {
    pub fn new(turn: &'turn Turn) -> Self {
        // SAFETY: it's our turn. What the call returns belongs to us.
        let raw = unsafe { made(FcPatternCreate()) };
        Self { raw, turn }
    }

    pub fn add_family(&mut self, family: &CStr) {
        // SAFETY: it's our turn. The call copies the name.
        unsafe { FcPatternAddString(self.raw.as_ptr(), FAMILY.as_ptr(), family.as_ptr()) };
    }

    /// Fonts of this family come first, but not before those that have the
    /// right language or character.
    pub fn add_similar_family(&mut self, family: &CStr) {
        let value = Value {
            kind: STRING,
            content: Content {
                text: family.as_ptr(),
            },
        };
        // SAFETY: it's our turn. The call copies the name.
        unsafe { FcPatternAddWeak(self.raw.as_ptr(), FAMILY.as_ptr(), value, 0) };
    }

    /// An upright style of normal width. `weight` goes from 0 to 215.
    pub fn add_style(&mut self, weight: c_int) {
        for (property, value) in [(WEIGHT, weight), (WIDTH, 100), (SLANT, 0)] {
            // SAFETY: it's our turn.
            unsafe { FcPatternAddInteger(self.raw.as_ptr(), property.as_ptr(), value) };
        }
    }

    /// Says that no language is preferred. Fontconfig would take the one of
    /// the user otherwise.
    pub fn add_undetermined_language(&mut self) {
        // SAFETY: it's our turn. The set is ours, and the pattern takes a copy.
        unsafe {
            let languages = made(FcLangSetCreate()).as_ptr();
            FcLangSetAdd(languages, c"und".as_ptr());
            FcPatternAddLangSet(self.raw.as_ptr(), LANGUAGE.as_ptr(), languages);
            FcLangSetDestroy(languages);
        }
    }

    pub fn add_character(&mut self, character: char) {
        // SAFETY: it's our turn. The set is ours, and the pattern takes a copy.
        unsafe {
            let characters = made(FcCharSetCreate()).as_ptr();
            FcCharSetAddChar(characters, character.into());
            FcPatternAddCharSet(self.raw.as_ptr(), CHARACTERS.as_ptr(), characters);
            FcCharSetDestroy(characters);
        }
    }

    pub fn families(&self) -> Vec<Family<'_>> {
        // SAFETY: the pattern is ours, and it can't change while the names are
        // borrowed.
        unsafe { families_of(self.raw.as_ptr(), self.turn) }
    }

    pub fn has(&self, character: char) -> bool {
        (0..)
            .map_while(|number| {
                let mut characters = ptr::null_mut();
                // SAFETY: it's our turn. The set belongs to the pattern, and
                // is only read if the call says that there is one.
                unsafe {
                    let result = FcPatternGetCharSet(
                        self.raw.as_ptr(),
                        CHARACTERS.as_ptr(),
                        number,
                        &mut characters,
                    );
                    (result == MATCH).then(|| FcCharSetHasChar(characters, character.into()) != 0)
                }
            })
            .any(|has| has)
    }

    /// The path of the file with this font.
    pub fn file(&self) -> Option<&CStr> {
        let mut file = ptr::null_mut();
        // SAFETY: it's our turn. The text belongs to the pattern, which can't
        // change while it is borrowed.
        unsafe {
            let result = FcPatternGetString(self.raw.as_ptr(), FILE.as_ptr(), 0, &mut file);
            (result == MATCH).then(|| CStr::from_ptr(file))
        }
    }

    /// The position of the font in its file, and the number of a style in the
    /// upper half.
    pub fn index(&self) -> c_int {
        let mut index = 0;
        // SAFETY: it's our turn. The call leaves the number alone if the
        // pattern has none.
        unsafe { FcPatternGetInteger(self.raw.as_ptr(), INDEX.as_ptr(), 0, &mut index) };
        index
    }

    pub fn keep(self) -> Kept {
        let kept = Kept(self.raw);
        // Its reference now belongs to `kept`.
        std::mem::forget(self);
        kept
    }
}

impl Drop for Pattern<'_> {
    fn drop(&mut self) {
        // SAFETY: it's our turn, and this reference belongs to us.
        unsafe { FcPatternDestroy(self.raw.as_ptr()) }
    }
}

/// A pattern that outlives its turn and never changes again.
pub struct Kept(NonNull<FcPattern>);

// SAFETY: a pattern isn't tied to a thread. Nobody outside of this crate has
// it, and whoever uses it here has the only turn. The program mustn't call an
// old Fontconfig in other ways at the same time, see `Turn`.
unsafe impl Send for Kept {}
// SAFETY: as above.
unsafe impl Sync for Kept {}

impl Clone for Kept {
    fn clone(&self) -> Self {
        let _turn = Turn::wait();
        // SAFETY: it's our turn. This adds the reference that the copy needs.
        unsafe { FcPatternReference(self.0.as_ptr()) };
        Self(self.0)
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        let _turn = Turn::wait();
        // SAFETY: it's our turn, and this reference belongs to us.
        unsafe { FcPatternDestroy(self.0.as_ptr()) }
    }
}

impl PartialEq for Kept {
    fn eq(&self, other: &Self) -> bool {
        let _turn = Turn::wait();
        // SAFETY: it's our turn, and both patterns are alive.
        unsafe { FcPatternEqual(self.0.as_ptr(), other.0.as_ptr()) != 0 }
    }
}

impl Eq for Kept {}

/// Whether Fontconfig takes both for the same name. It ignores case.
pub fn same_name(a: &CStr, b: &CStr, _: &Turn) -> bool {
    // SAFETY: it's our turn.
    unsafe { FcStrCmpIgnoreCase(a.as_ptr(), b.as_ptr()) == 0 }
}

/// All names in a pattern.
///
/// # Safety
///
/// The pattern has to be alive and mustn't change during `'a`.
unsafe fn families_of<'a>(pattern: *mut FcPattern, _: &'a Turn) -> Vec<Family<'a>> {
    (0..)
        .map_while(|number| {
            let mut value = Value {
                kind: 0,
                content: Content { number: 0. },
            };
            let mut binding = 0;
            // SAFETY: it's our turn, and the caller promises the rest. A family
            // is always a text.
            unsafe {
                let result = FcPatternGetWithBinding(
                    pattern,
                    FAMILY.as_ptr(),
                    number,
                    &mut value,
                    &mut binding,
                );
                (result == MATCH && value.kind == STRING).then(|| Family {
                    name: CStr::from_ptr(value.content.text),
                    weak: binding == WEAK,
                })
            }
        })
        .collect()
}

/// Fontconfig only returns null instead of a new object without any memory.
fn made<T>(object: *mut T) -> NonNull<T> {
    NonNull::new(object).expect("memory for Fontconfig")
}

const FAMILY: &CStr = c"family";
const WEIGHT: &CStr = c"weight";
const WIDTH: &CStr = c"width";
const SLANT: &CStr = c"slant";
const LANGUAGE: &CStr = c"lang";
const CHARACTERS: &CStr = c"charset";
const FILE: &CStr = c"file";
const INDEX: &CStr = c"index";

/// `FcSetSystem` and `FcSetApplication`
const SYSTEM: c_int = 0;
const APPLICATION: c_int = 1;
/// `FcMatchPattern`
const FOR_REQUESTS: c_int = 0;
/// `FcResultMatch`
const MATCH: c_int = 0;
/// `FcTypeString`
const STRING: c_int = 3;
/// `FcValueBindingWeak`
const WEAK: c_int = 0;

/// Only used behind pointers.
#[repr(C)]
struct FcConfig {
    _private: [u8; 0],
}

/// Only used behind pointers.
#[repr(C)]
struct FcPattern {
    _private: [u8; 0],
}

/// Only used behind pointers.
#[repr(C)]
struct FcLangSet {
    _private: [u8; 0],
}

/// Only used behind pointers.
#[repr(C)]
struct FcCharSet {
    _private: [u8; 0],
}

/// `FcFontSet`
#[repr(C)]
struct FontSet {
    count: c_int,
    _room: c_int,
    patterns: *const *mut FcPattern,
}

/// `FcValue`
#[repr(C)]
struct Value {
    kind: c_int,
    content: Content,
}

/// The two of its kinds that give this union its size and alignment.
#[repr(C)]
union Content {
    text: *const c_char,
    number: f64,
}

#[link(name = "fontconfig")]
unsafe extern "C" {
    fn FcInitLoadConfigAndFonts() -> *mut FcConfig;
    #[cfg(test)]
    fn FcConfigCreate() -> *mut FcConfig;
    #[cfg(test)]
    fn FcConfigParseAndLoad(config: *mut FcConfig, file: *const c_char, complain: c_int) -> c_int;
    #[cfg(test)]
    fn FcConfigBuildFonts(config: *mut FcConfig) -> c_int;
    fn FcConfigDestroy(config: *mut FcConfig);
    fn FcConfigGetSysRoot(config: *const FcConfig) -> *const c_char;
    fn FcConfigGetFonts(config: *mut FcConfig, set: c_int) -> *const FontSet;
    fn FcConfigSubstitute(config: *mut FcConfig, pattern: *mut FcPattern, kind: c_int) -> c_int;
    fn FcDefaultSubstitute(pattern: *mut FcPattern);
    fn FcFontMatch(
        config: *mut FcConfig,
        pattern: *mut FcPattern,
        result: *mut c_int,
    ) -> *mut FcPattern;

    fn FcPatternCreate() -> *mut FcPattern;
    fn FcPatternReference(pattern: *mut FcPattern);
    fn FcPatternDestroy(pattern: *mut FcPattern);
    fn FcPatternEqual(a: *const FcPattern, b: *const FcPattern) -> c_int;
    fn FcPatternAddString(
        pattern: *mut FcPattern,
        object: *const c_char,
        text: *const c_char,
    ) -> c_int;
    fn FcPatternAddWeak(
        pattern: *mut FcPattern,
        object: *const c_char,
        value: Value,
        append: c_int,
    ) -> c_int;
    fn FcPatternAddInteger(pattern: *mut FcPattern, object: *const c_char, number: c_int) -> c_int;
    fn FcPatternAddLangSet(
        pattern: *mut FcPattern,
        object: *const c_char,
        languages: *const FcLangSet,
    ) -> c_int;
    fn FcPatternAddCharSet(
        pattern: *mut FcPattern,
        object: *const c_char,
        characters: *const FcCharSet,
    ) -> c_int;
    fn FcPatternGetWithBinding(
        pattern: *const FcPattern,
        object: *const c_char,
        number: c_int,
        value: *mut Value,
        binding: *mut c_int,
    ) -> c_int;
    fn FcPatternGetString(
        pattern: *const FcPattern,
        object: *const c_char,
        number: c_int,
        text: *mut *mut c_char,
    ) -> c_int;
    fn FcPatternGetInteger(
        pattern: *const FcPattern,
        object: *const c_char,
        number: c_int,
        value: *mut c_int,
    ) -> c_int;
    fn FcPatternGetCharSet(
        pattern: *const FcPattern,
        object: *const c_char,
        number: c_int,
        characters: *mut *mut FcCharSet,
    ) -> c_int;

    fn FcLangSetCreate() -> *mut FcLangSet;
    fn FcLangSetAdd(languages: *mut FcLangSet, language: *const c_char) -> c_int;
    fn FcLangSetDestroy(languages: *mut FcLangSet);
    fn FcCharSetCreate() -> *mut FcCharSet;
    fn FcCharSetAddChar(characters: *mut FcCharSet, character: c_uint) -> c_int;
    fn FcCharSetHasChar(characters: *const FcCharSet, character: c_uint) -> c_int;
    fn FcCharSetDestroy(characters: *mut FcCharSet);
    fn FcStrCmpIgnoreCase(a: *const c_char, b: *const c_char) -> c_int;
}
