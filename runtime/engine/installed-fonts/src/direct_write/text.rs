//! The text that DirectWrite should find a font for. It asks for it bit by bit.

use std::ptr;
use windows::{
    Win32::Graphics::DirectWrite::{
        DWRITE_READING_DIRECTION, DWRITE_READING_DIRECTION_LEFT_TO_RIGHT,
        IDWriteNumberSubstitution, IDWriteTextAnalysisSource, IDWriteTextAnalysisSource_Impl,
    },
    core::{HSTRING, OutRef, Result, implement},
};

/// A single character. `digits` says how to show numbers.
pub fn of_character(
    character: char,
    language: &HSTRING,
    digits: IDWriteNumberSubstitution,
) -> IDWriteTextAnalysisSource {
    let text = Text {
        units: character.encode_utf16(&mut [0; 2]).to_vec(),
        language: language.clone(),
        digits,
    };
    text.into()
}

/// Nothing in here changes, so what DirectWrite gets stays valid as long as
/// it has the text.
#[implement(IDWriteTextAnalysisSource)]
struct Text {
    units: Vec<u16>,
    language: HSTRING,
    digits: IDWriteNumberSubstitution,
}

impl IDWriteTextAnalysisSource_Impl for Text_Impl {
    fn GetTextAtPosition(
        &self,
        position: u32,
        start: *mut *mut u16,
        length: *mut u32,
    ) -> Result<()> {
        let after = self.units.get(position as usize..).unwrap_or_default();
        // SAFETY: DirectWrite passes both.
        unsafe { give(after, start, length) };
        Ok(())
    }

    fn GetTextBeforePosition(
        &self,
        position: u32,
        start: *mut *mut u16,
        length: *mut u32,
    ) -> Result<()> {
        let position = position as usize;
        let inside = position < self.units.len();
        let before = if inside { &self.units[..position] } else { &[] };
        // SAFETY: DirectWrite passes both.
        unsafe { give(before, start, length) };
        Ok(())
    }

    fn GetParagraphReadingDirection(&self) -> DWRITE_READING_DIRECTION {
        DWRITE_READING_DIRECTION_LEFT_TO_RIGHT
    }

    fn GetLocaleName(&self, _: u32, _: *mut u32, name: *mut *mut u16) -> Result<()> {
        // It could also say how long the language stays the same. Skia doesn't
        // say it, and the default font may depend on what DirectWrite makes of
        // that.
        // SAFETY: DirectWrite passes the name.
        unsafe { *name = self.language.as_ptr().cast_mut() };
        Ok(())
    }

    fn GetNumberSubstitution(
        &self,
        _: u32,
        _: *mut u32,
        digits: OutRef<IDWriteNumberSubstitution>,
    ) -> Result<()> {
        digits.write(Some(self.digits.clone()))
    }
}

/// Says where a part of the text is, and null if it is empty.
///
/// # Safety
///
/// Both pointers have to be valid for writing.
unsafe fn give(part: &[u16], start: *mut *mut u16, length: *mut u32) {
    let first = part.first().map_or(ptr::null(), ptr::from_ref);
    // SAFETY: the caller promises it.
    unsafe {
        *start = first.cast_mut();
        *length = part.len() as u32;
    }
}
