//! Not a test of anything. It writes the raw audio that the .flac test files are encoded from.
//! Run by tests/fixtures/make.sh.
mod common;

#[test]
#[ignore = "only run by tests/fixtures/make.sh"]
fn write_raw_audio() {
    let dir = common::fixture("raw");
    std::fs::create_dir_all(&dir).unwrap();
    for (name, bits, _rate, channels, frames) in common::TONES.into_iter().chain([common::TONE_32]) {
        let samples = common::signal(bits, channels, frames);
        std::fs::write(dir.join(name.replace(".flac", ".raw")), common::raw_pcm(&samples, bits)).unwrap();
    }
}
