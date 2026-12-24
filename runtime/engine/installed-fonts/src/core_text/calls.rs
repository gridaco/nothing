//! What this crate asks Core Text, as safe calls.

use objc2_core_foundation::{
    CFArray, CFData, CFDictionary, CFIndex, CFNumber, CFRange, CFRetained, CFSet, CFString, CFType,
    CGFloat, Type, kCFTypeSetCallBacks,
};
use objc2_core_graphics::CGFont;
use std::{ffi::c_void, ptr, ptr::NonNull};

/// What a font should be like (`CTFontDescriptor`).
pub struct Descriptor(CFRetained<CFType>);

/// One font (`CTFont`). Two are equal if they are the same font with the same
/// size, and all of them have the same size here.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Font(CFRetained<CFType>);

// SAFETY: a font never changes, and the headers of Core Text say that all of
// its functions can be called from any thread.
unsafe impl Send for Font {}
// SAFETY: as above.
unsafe impl Sync for Font {}

/// The names of all families, sorted by the system.
pub fn families() -> Option<CFRetained<CFArray<CFString>>> {
    // SAFETY: the call returns an array of strings, which belongs to us.
    unsafe { owned(CTFontManagerCopyAvailableFontFamilyNames()) }
}

pub fn axis_identifier() -> &'static CFString {
    // SAFETY: Core Text sets this constant when it is loaded.
    unsafe { kCTFontVariationAxisIdentifierKey }
}

pub fn axis_default() -> &'static CFString {
    // SAFETY: Core Text sets this constant when it is loaded.
    unsafe { kCTFontVariationAxisDefaultValueKey }
}

impl Descriptor {
    /// An upright font of normal width. `weight` goes from -1 to 1.
    pub fn new(family: Option<&CFString>, weight: CGFloat) -> Self {
        let weight = CFNumber::new_cgfloat(weight);
        let normal = CFNumber::new_cgfloat(0.);
        // SAFETY: Core Text sets these constants when it is loaded.
        let (names, traits_name, family_name) = unsafe {
            (
                [kCTFontWeightTrait, kCTFontWidthTrait, kCTFontSlantTrait],
                kCTFontTraitsAttribute,
                kCTFontFamilyNameAttribute,
            )
        };
        let traits = CFDictionary::from_slices(&names, &[&*weight, &*normal, &*normal]);
        let mut names = vec![traits_name];
        let mut values: Vec<&CFType> = vec![(*traits).as_ref()];
        if let Some(family) = family {
            names.push(family_name);
            values.push(family);
        }
        let attributes = CFDictionary::from_slices(&names, &values);
        // SAFETY: the dictionary holds what the headers ask for under these
        // names: a string and a dictionary of numbers. The call never returns
        // null, and what it returns belongs to us.
        Self(unsafe {
            CFRetained::from_raw(CTFontDescriptorCreateWithAttributes(attributes.as_opaque()))
        })
    }

    /// The installed font that comes closest, but only one of the same family.
    pub fn in_same_family(&self) -> Option<Self> {
        // SAFETY: Core Text sets this constant when it is loaded. The set is
        // made of one string, which its callbacks keep alive.
        let family = unsafe {
            let mut names = [ptr::from_ref(kCTFontFamilyNameAttribute).cast()];
            CFSet::new(None, names.as_mut_ptr(), 1, &kCFTypeSetCallBacks)
        }?;
        // SAFETY: we pass a descriptor and a set of attribute names. What the
        // call returns belongs to us.
        unsafe {
            owned(CTFontDescriptorCreateMatchingFontDescriptor(
                &self.0, &family,
            ))
        }
        .map(Self)
    }

    /// The font that comes closest, of any family.
    pub fn font(&self) -> Option<Font> {
        // SAFETY: we pass a descriptor. The size 0 and no matrix mean the
        // default ones. What the call returns belongs to us.
        unsafe { owned(CTFontCreateWithFontDescriptor(&self.0, 0., ptr::null())) }.map(Font)
    }
}

impl Font {
    pub fn family(&self) -> String {
        // SAFETY: we pass a font. The string that the call returns belongs to
        // us.
        unsafe { owned::<CFString>(CTFontCopyFamilyName(&self.0)) }
            .map(|name| name.to_string())
            .unwrap_or_default()
    }

    pub fn is_bold(&self) -> bool {
        // SAFETY: we pass a font.
        unsafe { CTFontGetSymbolicTraits(&self.0) & BOLD != 0 }
    }

    /// The bold font of the same family, if there is one.
    pub fn bold(&self) -> Option<Self> {
        // SAFETY: we pass a font. The size 0 and no matrix leave both as they
        // are. What the call returns belongs to us.
        unsafe {
            let traits = CTFontGetSymbolicTraits(&self.0) | BOLD;
            owned(CTFontCreateCopyWithSymbolicTraits(
                &self.0,
                0.,
                ptr::null(),
                traits,
                traits,
            ))
        }
        .map(Self)
    }

    pub fn has(&self, character: char) -> bool {
        let mut units = [0; 2];
        let count = character.encode_utf16(&mut units).len();
        let mut glyphs = [0; 2];
        // SAFETY: we pass a font, and both arrays have room for `count`.
        unsafe {
            CTFontGetGlyphsForCharacters(
                &self.0,
                units.as_ptr(),
                glyphs.as_mut_ptr(),
                count as CFIndex,
            )
        }
    }

    /// The font that Core Text shows this character with where this font is
    /// asked for. That can be this font, and one that lacks the character too.
    pub fn replacement(&self, character: char) -> Option<Self> {
        let mut units = [0; 2];
        let units = character.encode_utf16(&mut units);
        // Not from UTF-8: U+FEFF would be a byte order mark there, and dropped.
        // SAFETY: we pass a slice, which the call copies.
        let text =
            unsafe { CFString::with_characters(None, units.as_ptr(), units.len() as CFIndex) }?;
        let all = CFRange {
            location: 0,
            length: text.length(),
        };
        // "Undetermined": no language is preferred.
        let language = CFString::from_static_str("und");
        // SAFETY: we pass a font, a text with a range that lies inside of it,
        // and a language. What the call returns belongs to us.
        unsafe {
            owned(CTFontCreateForStringWithLanguage(
                &self.0, &text, all, &language,
            ))
        }
        .map(Self)
    }

    /// One of the formats in `kCTFontFormatAttribute`.
    pub fn format(&self) -> Option<i32> {
        // SAFETY: we pass a font and an attribute that Core Text set when it
        // was loaded. What the call returns belongs to us.
        unsafe { owned::<CFType>(CTFontCopyAttribute(&self.0, kCTFontFormatAttribute)) }?
            .downcast_ref::<CFNumber>()?
            .as_i32()
    }

    pub fn tables(&self) -> Vec<[u8; 4]> {
        // SAFETY: we pass a font. The array that the call returns belongs to
        // us. It holds the tags themselves, as numbers instead of objects.
        let Some(tags) =
            (unsafe { owned::<CFArray>(CTFontCopyAvailableTables(&self.0, NO_OPTIONS)) })
        else {
            return Vec::new();
        };
        (0..tags.count())
            // SAFETY: the index lies inside of the array.
            .map(|index| unsafe { tags.value_at_index(index) } as usize as u32)
            .map(u32::to_be_bytes)
            .collect()
    }

    pub fn table(&self, tag: [u8; 4]) -> Option<Vec<u8>> {
        let tag = u32::from_be_bytes(tag);
        // SAFETY: we pass a font. What both calls return belongs to us.
        let (table, graphics) = unsafe {
            let table = owned::<CFData>(CTFontCopyTable(&self.0, tag, NO_OPTIONS));
            let graphics = match table {
                Some(_) => None,
                None => owned::<CGFont>(CTFontCopyGraphicsFont(&self.0, ptr::null_mut())),
            };
            (table, graphics)
        };
        // Core Graphics can know a table that Core Text doesn't.
        table
            .or_else(|| CGFont::table_for_tag(graphics.as_deref(), tag))
            .map(|table| table.to_vec())
    }

    /// The axes of a variable font, each with its identifier and default.
    pub fn variation_axes(&self) -> Option<CFRetained<CFArray<CFDictionary<CFString, CFType>>>> {
        // SAFETY: we pass a font and an attribute that Core Text set when it
        // was loaded. What the calls return belongs to us.
        let axes = unsafe {
            owned::<CFType>(CTFontCopyFontDescriptor(&self.0)).and_then(|descriptor| {
                owned::<CFType>(CTFontDescriptorCopyAttribute(
                    &descriptor,
                    kCTFontVariationAxesAttribute,
                ))
            })
        }
        .and_then(|axes| axes.downcast::<CFArray>().ok())
        // SAFETY: as above.
        .or_else(|| unsafe { owned::<CFArray>(CTFontCopyVariationAxes(&self.0)) })?;
        // SAFETY: the headers say that these arrays hold one dictionary for
        // each axis, with strings as names.
        Some(unsafe { CFRetained::cast_unchecked(axes) })
    }

    /// The values that differ from the defaults, by the identifiers of the
    /// axes. None if the font isn't variable.
    pub fn variation(&self) -> Option<CFRetained<CFDictionary<CFType, CFType>>> {
        // SAFETY: we pass a font. The dictionary that the call returns belongs
        // to us and holds numbers under numbers.
        unsafe { owned(CTFontCopyVariation(&self.0)) }
    }
}

/// Takes over what a call returned that has "Create" or "Copy" in its name.
///
/// # Safety
///
/// `object` has to be null, or an object of the type `T` with one reference
/// that nobody else gives back.
unsafe fn owned<T: Type>(object: *const T) -> Option<CFRetained<T>> {
    // SAFETY: promised by the caller.
    NonNull::new(object.cast_mut()).map(|object| unsafe { CFRetained::from_raw(object) })
}

/// `kCTFontTraitBold`
const BOLD: u32 = 1 << 1;
/// `kCTFontTableOptionNoOptions`
const NO_OPTIONS: u32 = 0;

#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    static kCTFontTraitsAttribute: &'static CFString;
    static kCTFontFamilyNameAttribute: &'static CFString;
    static kCTFontFormatAttribute: &'static CFString;
    static kCTFontVariationAxesAttribute: &'static CFString;
    static kCTFontWeightTrait: &'static CFString;
    static kCTFontWidthTrait: &'static CFString;
    static kCTFontSlantTrait: &'static CFString;
    static kCTFontVariationAxisIdentifierKey: &'static CFString;
    static kCTFontVariationAxisDefaultValueKey: &'static CFString;

    fn CTFontManagerCopyAvailableFontFamilyNames() -> *const CFArray<CFString>;
    fn CTFontDescriptorCreateWithAttributes(attributes: &CFDictionary) -> NonNull<CFType>;
    fn CTFontDescriptorCreateMatchingFontDescriptor(
        descriptor: &CFType,
        mandatory: &CFSet,
    ) -> *const CFType;
    fn CTFontDescriptorCopyAttribute(descriptor: &CFType, attribute: &CFString) -> *const CFType;
    fn CTFontCreateWithFontDescriptor(
        descriptor: &CFType,
        size: CGFloat,
        matrix: *const c_void,
    ) -> *const CFType;
    fn CTFontCreateCopyWithSymbolicTraits(
        font: &CFType,
        size: CGFloat,
        matrix: *const c_void,
        value: u32,
        mask: u32,
    ) -> *const CFType;
    fn CTFontCreateForStringWithLanguage(
        font: &CFType,
        text: &CFString,
        range: CFRange,
        language: &CFString,
    ) -> *const CFType;
    fn CTFontGetGlyphsForCharacters(
        font: &CFType,
        units: *const u16,
        glyphs: *mut u16,
        count: CFIndex,
    ) -> bool;
    fn CTFontGetSymbolicTraits(font: &CFType) -> u32;
    fn CTFontCopyFamilyName(font: &CFType) -> *const CFString;
    fn CTFontCopyAttribute(font: &CFType, attribute: &CFString) -> *const CFType;
    fn CTFontCopyFontDescriptor(font: &CFType) -> *const CFType;
    fn CTFontCopyVariationAxes(font: &CFType) -> *const CFArray;
    fn CTFontCopyVariation(font: &CFType) -> *const CFDictionary<CFType, CFType>;
    fn CTFontCopyGraphicsFont(font: &CFType, attributes: *mut c_void) -> *const CGFont;
    fn CTFontCopyAvailableTables(font: &CFType, options: u32) -> *const CFArray;
    fn CTFontCopyTable(font: &CFType, tag: u32, options: u32) -> *const CFData;
}
