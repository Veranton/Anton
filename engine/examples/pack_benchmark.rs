//! Repeated in-memory scans isolate rule evaluation from broker and filesystem costs.
use anton_engine::{inspect_with_pack, Pack};
use std::{env, fs, time::Instant};

fn main() {
    let mut args = env::args().skip(1);
    let source = fs::read(args.next().expect("diagnostic pack path")).unwrap();
    let mut source: serde_json::Value = serde_json::from_slice(&source).unwrap();
    if let Some(path) = args.next() {
        let candidate: serde_json::Value =
            serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        source["rules"]
            .as_array_mut()
            .unwrap()
            .extend(candidate["rules"].as_array().unwrap().iter().cloned());
    }
    let pack = Pack::compile(&serde_json::to_vec(&source).unwrap()).unwrap();
    let mut input = [0x61u8; 4096];
    let start = Instant::now();
    for n in 0u64..10_000 {
        input[..8].copy_from_slice(&n.to_le_bytes());
        let result = inspect_with_pack(input.as_slice(), &pack).unwrap();
        assert!(result.complete && result.evidence.is_empty() && result.bytes_inspected == 4096);
    }
    println!("{}", start.elapsed().as_nanos());
}
