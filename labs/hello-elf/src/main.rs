//! A host-side lab for inspecting Rust executables without an ESP board.

// This read-only array lets you experiment with the size of .rodata.
// Change both 128s to 4096, rebuild and inspect the file again.
static SAMPLES: [u8; 128] = [42; 128];

fn average(samples: &[u8]) -> Option<u32> {
    let sum: u32 = samples.iter().map(|&sample| u32::from(sample)).sum();
    sum.checked_div(samples.len() as u32)
}

fn main() {
    // Keep the compiler from precomputing the entire experiment.
    let samples = std::hint::black_box(&SAMPLES);
    println!("Average sensor reading: {:?}", average(samples));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn readings() {
        assert_eq!(average(&[]), None);
        assert_eq!(average(&[10, 20, 30]), Some(20));
    }
}
