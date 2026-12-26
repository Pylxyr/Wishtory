// The four faces the app is set in. Nothing is drawn before they are here, so that no text moves when one arrives. They lie on
// the same disk, so that takes a few milliseconds; one that never comes holds nothing up for more than a second.
const FACES = ['Onest Variable', 'Philosopher', 'Josefin Sans Variable', 'Dela Gothic One'];
const PATIENCE_MS = 1000;

export function fontsReady(): Promise<unknown> {
  // With the letters of the extended file as well, and for Onest, which writes what people call their accounts, Cyrillic.
  const loads = FACES.map((face) => document.fonts.load(`1em "${face}"`, face === 'Onest Variable' ? 'a\u0141\u0436' : 'a\u0141'));
  return Promise.race([Promise.all(loads).catch(() => {}), new Promise((done) => setTimeout(done, PATIENCE_MS))]);
}
