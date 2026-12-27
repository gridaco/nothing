//! Fonts on Windows.

mod text;

use crate::{Axis, FontData};
use std::{
    hash::{Hash, Hasher},
    io, ptr, slice,
};
use windows::{
    Win32::{Globalization::GetUserDefaultLocaleName, Graphics::DirectWrite::*},
    core::{BOOL, HSTRING, Interface, PCWSTR},
};

/// A font that is installed later shows up in a new one, after a moment.
pub struct Fonts {
    factory: IDWriteFactory2,
    collection: IDWriteFontCollection,
    fallback: IDWriteFontFallback,
    /// The language of the user, such as `ko-KR`.
    language: HSTRING,
}

impl Fonts {
    pub fn new() -> io::Result<Self> {
        let mut collection = None;
        // SAFETY: the calls only write to what they are given.
        unsafe {
            let factory: IDWriteFactory2 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            factory.GetSystemFontCollection(&mut collection, false)?;
            Ok(Self {
                collection: collection.ok_or(io::ErrorKind::NotFound)?,
                fallback: factory.GetSystemFontFallback()?,
                factory,
                language: language_of_user(),
            })
        }
    }

    pub fn of_family(&self, family: &str, weight: u16) -> Option<Font> {
        let (mut index, mut exists) = (0, BOOL(0));
        // SAFETY: the name ends with a NUL, and the call only writes to the
        // two numbers.
        let font = unsafe {
            self.collection
                .FindFamilyName(&HSTRING::from(family), &mut index, &mut exists)
                .ok()?;
            if !exists.as_bool() {
                return None;
            }
            self.collection
                .GetFontFamily(index)
                .ok()?
                .GetFirstMatchingFont(
                    scaled(weight),
                    DWRITE_FONT_STRETCH_NORMAL,
                    DWRITE_FONT_STYLE_NORMAL,
                )
        };
        Font::new(&font.ok()?)
    }

    pub fn default(&self, weight: u16) -> Option<Font> {
        self.mapped(' ', &self.language, None, weight)
    }

    pub fn of_every_family(&self, weight: u16) -> impl Iterator<Item = Font> {
        // SAFETY: the call only returns a number.
        let count = unsafe { self.collection.GetFontFamilyCount() };
        (0..count).filter_map(move |index| self.of_family(&self.family(index)?, weight))
    }

    /// The name of a family in the language of the user, or else its first.
    fn family(&self, index: u32) -> Option<String> {
        let (mut number, mut exists) = (0, BOOL(0));
        // SAFETY: the language ends with a NUL, and the call only writes to
        // the two numbers.
        let names = unsafe {
            let names = self.collection.GetFontFamily(index).ok()?.GetFamilyNames();
            let names = names.ok()?;
            // Without an answer `exists` stays false.
            let _ = names.FindLocaleName(&self.language, &mut number, &mut exists);
            names
        };
        name(&names, if exists.as_bool() { number } else { 0 })
    }

    pub fn with_character(&self, family: &str, weight: u16, character: char) -> Option<Font> {
        // No language is preferred.
        let undetermined = HSTRING::from("und");
        self.mapped(character, &undetermined, Some(&family.into()), weight)
    }

    /// What DirectWrite takes to show a character, in the style of a family if
    /// there is one.
    fn mapped(
        &self,
        character: char,
        language: &HSTRING,
        family: Option<&HSTRING>,
        weight: u16,
    ) -> Option<Font> {
        let (mut length, mut font, mut scale) = (0, None, 0.);
        // SAFETY: the names end with a NUL and outlive the calls, which only
        // write to the last three.
        unsafe {
            let digits = self.factory.CreateNumberSubstitution(
                DWRITE_NUMBER_SUBSTITUTION_METHOD_NONE,
                language,
                true,
            );
            self.fallback
                .MapCharacters(
                    &text::of_character(character, language, digits.ok()?),
                    0,
                    character.len_utf16() as u32,
                    &self.collection,
                    family.map_or(PCWSTR::null(), |family| PCWSTR(family.as_ptr())),
                    scaled(weight),
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    &mut length,
                    &mut font,
                    &mut scale,
                )
                .ok()?;
        }
        Font::new(&font?)
    }
}

/// DirectWrite has the same scale, but its documentation calls more than 999
/// invalid. Skia asks for 1000 all the same. This is the only place where we do
/// something else, because 999 finds the font that was meant.
fn scaled(weight: u16) -> DWRITE_FONT_WEIGHT {
    DWRITE_FONT_WEIGHT(weight.min(999).into())
}

/// Empty if Windows doesn't say.
fn language_of_user() -> HSTRING {
    // As long as Windows allows (`LOCALE_NAME_MAX_LENGTH`), with a NUL.
    let mut name = [0; 85];
    // SAFETY: the call gets the length of the array along with it.
    let length = unsafe { GetUserDefaultLocaleName(&mut name) };
    HSTRING::from_wide(&name[..(length.max(1) - 1) as usize])
}

/// One of the names of a family.
fn name(names: &IDWriteLocalizedStrings, number: u32) -> Option<String> {
    // SAFETY: the array has room for the name and the NUL after it.
    unsafe {
        let length = names.GetStringLength(number).ok()? as usize;
        let mut name = vec![0; length + 1];
        names.GetString(number, &mut name).ok()?;
        Some(String::from_utf16_lossy(&name[..length]))
    }
}

#[derive(Clone)]
pub struct Font(IDWriteFontFace3);

impl Font {
    fn new(font: &IDWriteFont) -> Option<Self> {
        // SAFETY: the call only returns a new object.
        let face = unsafe { font.CreateFontFace() };
        face.ok()?.cast().ok().map(Self)
    }

    /// The first name, in whatever language.
    pub fn family(&self) -> String {
        // SAFETY: the call only returns a new object.
        let names = unsafe { self.0.GetFamilyNames() };
        names
            .ok()
            .and_then(|names| name(&names, 0))
            .unwrap_or_default()
    }

    pub fn read(&self) -> io::Result<FontData> {
        let file = self.file()?;
        let key = key(&file)?;
        // SAFETY: the key has the length that goes with it. The bytes of the
        // file stay where they are until they are released. There may be no
        // place for them if there are none, so we don't ask for that.
        let bytes = unsafe {
            let loader = file.GetLoader()?;
            let stream = loader.CreateStreamFromKey(key.as_ptr().cast(), key.len() as u32)?;
            let size = stream.GetFileSize()?;
            if size == 0 {
                return Err(io::Error::other("the file of the font is empty"));
            }
            let (mut start, mut fragment) = (ptr::null_mut(), ptr::null_mut());
            stream.ReadFileFragment(&mut start, 0, size, &mut fragment)?;
            let bytes = slice::from_raw_parts(start.cast::<u8>(), size as usize).to_vec();
            stream.ReleaseFileFragment(fragment);
            bytes
        };
        Ok(FontData {
            bytes,
            // SAFETY: the call only returns a number.
            index: unsafe { self.0.GetIndex() },
            axes: self.axes().unwrap_or_default(),
        })
    }

    fn file(&self) -> io::Result<IDWriteFontFile> {
        let (mut count, mut file) = (0, None);
        // SAFETY: without a list the call only writes how many files there
        // are. For a single one there is room.
        unsafe {
            self.0.GetFiles(&mut count, None)?;
            if count == 1 {
                self.0.GetFiles(&mut count, Some(&mut file))?;
            }
        }
        file.ok_or_else(|| io::Error::other(format!("the font has {count} files")))
    }

    /// None if it doesn't have any, or if Windows is older than variable
    /// fonts (Windows 10 1709).
    fn axes(&self) -> Option<Vec<Axis>> {
        let face: IDWriteFontFace5 = self.0.cast().ok()?;
        // SAFETY: the list is as long as the call for the values demands.
        unsafe {
            if !face.HasVariations().as_bool() {
                return None;
            }
            let font = face.GetFontResource().ok()?;
            let count = face.GetFontAxisValueCount();
            let mut values = vec![DWRITE_FONT_AXIS_VALUE::default(); count as usize];
            face.GetFontAxisValues(&mut values).ok()?;
            let axes = (0..count).zip(values).filter(|&(number, _)| {
                // Windows also lists what the font can't change.
                let attributes = font.GetFontAxisAttributes(number);
                attributes.contains(DWRITE_FONT_AXIS_ATTRIBUTES_VARIABLE)
            });
            Some(
                axes.map(|(_, axis)| Axis {
                    tag: axis.axisTag.0.to_le_bytes(),
                    value: axis.value,
                })
                .collect(),
            )
        }
    }

    /// Its file, its position in the file, and whether Windows makes it bolder
    /// than it is.
    fn place(&self) -> Option<(Vec<u8>, u32, i32)> {
        let file = self.file().ok()?;
        let key = key(&file).ok()?.to_vec();
        // SAFETY: the calls only return numbers.
        let (index, simulations) = unsafe { (self.0.GetIndex(), self.0.GetSimulations()) };
        Some((key, index, simulations.0))
    }
}

/// What tells a file apart from others.
fn key(file: &IDWriteFontFile) -> io::Result<&[u8]> {
    let (mut start, mut size) = (ptr::null_mut(), 0);
    // SAFETY: the key belongs to the file and doesn't change.
    unsafe {
        file.GetReferenceKey(&mut start, &mut size)?;
        Ok(slice::from_raw_parts(start.cast(), size as usize))
    }
}

impl PartialEq for Font {
    fn eq(&self, other: &Self) -> bool {
        match self.0.cast::<IDWriteFontFace5>() {
            // SAFETY: the call only compares.
            Ok(face) => unsafe { face.Equals(&other.0).as_bool() },
            // Windows can compare fonts since it knows variable ones.
            Err(_) => {
                let place = self.place();
                self.0 == other.0 || place.is_some() && place == other.place()
            }
        }
    }
}

impl Eq for Font {}

impl Hash for Font {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.place().hash(state);
    }
}

#[cfg(test)]
mod tests {
    use super::{Fonts, scaled};

    #[test]
    fn weights_have_the_scale_of_direct_write() {
        let weights = [1, 400, 950, 999, 1000, 2000];
        let expected = [1, 400, 950, 999, 999, 999];
        assert_eq!(weights.map(|weight| scaled(weight).0), expected);
    }

    /// Whatever the default is, it has a bold font.
    #[test]
    fn the_default_minds_the_weight() {
        let fonts = Fonts::new().unwrap();
        assert!(fonts.default(400).unwrap() != fonts.default(700).unwrap());
    }

    /// Chinese characters look different in Japan, so their font depends on
    /// the language. We name none, and don't take the one of the user.
    #[test]
    fn a_character_comes_without_a_language() {
        let mut fonts = Fonts::new().unwrap();
        let answers = ["ja-JP", "ko-KR", "zh-CN"].map(|language| {
            fonts.language = language.into();
            let font = fonts.with_character("Arial", 400, '骨');
            font.map(|font| font.family())
        });
        assert!(
            answers.iter().all(|font| *font == answers[0]),
            "{answers:?}"
        );
    }

    /// Nobody names a font in Klingon.
    #[test]
    fn a_family_has_a_name_in_any_language() {
        let mut fonts = Fonts::new().unwrap();
        fonts.language = "tlh".into();
        let mut families = fonts.of_every_family(400).map(|font| font.family());
        assert!(families.any(|family| family == "Arial"));
    }

    /// This family has no bold font.
    #[test]
    fn a_font_that_windows_makes_bolder_is_another_one() {
        let fonts = Fonts::new().unwrap();
        let [regular, bolder] =
            [400, 700].map(|weight| fonts.of_family("Lucida Console", weight).unwrap());
        assert!(regular != bolder);
        // What counts on a Windows that can't compare fonts itself.
        assert!(regular.place() != bolder.place());
        assert_eq!(regular.read().unwrap(), bolder.read().unwrap());
    }
}
