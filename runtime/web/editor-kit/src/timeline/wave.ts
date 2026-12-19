/**
 * The range of loudness a waveform shows, in decibels below full scale. A peak
 * arrives as a byte, so its quietest step, 1/255, is about 48 dB down. Silence
 * stays flat and the quietest sound that can arrive still shows.
 */
export const waveRange = 48;

/**
 * How much of a clip's height a peak of 0 to 255 fills, from 0 to 1. Height
 * follows loudness in decibels, as Final Cut Pro and Premiere draw a wave, so
 * a quiet sound shows and a loud one does not fill every column.
 */
export function waveLevel(peak: number) {
  if (!(peak > 0)) return 0;
  const decibels = 20 * Math.log10(Math.min(peak, 255) / 255);
  return Math.max(0, 1 + decibels / waveRange);
}
