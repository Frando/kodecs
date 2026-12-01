//! The differential fuzz target over its checked-in corpus: kodecs-h264's test streams, and
//! each input the fuzzer found failing, under `kodecs-h264/fuzz/regressions/differential/`.

use std::path::Path;

use kodecs_h264_reference::fuzz::differential;

#[test]
fn corpus() {
	let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../kodecs-h264");
	let mut inputs = 0;
	for dir in [root.join("tests/data"), root.join("fuzz/regressions/differential")] {
		// Skip only a missing directory, so an unreadable one fails instead of passing empty.
		if !dir.try_exists().expect("checking the corpus directory") {
			continue;
		}
		for entry in std::fs::read_dir(&dir).expect("reading the corpus directory") {
			let path = entry.expect("reading the corpus directory").path();
			let data = std::fs::read(&path).expect("reading a corpus input");
			differential(&data);
			inputs += 1;
		}
	}
	assert!(inputs > 0, "the corpus holds inputs");
}
