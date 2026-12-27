//! Screen regions work on Linux only so far.
#![cfg(target_os = "linux")]

use std::path::Path;

use sdich_core::ocr::recognize;

/// Edit distance over characters.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, left) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, right) in b.iter().enumerate() {
            let substitute = diagonal + usize::from(left != *right);
            diagonal = row[j + 1];
            row[j + 1] = substitute.min(row[j] + 1).min(diagonal + 1);
        }
    }
    row[b.len()]
}

#[test]
fn ocr_reads_the_english_fixture() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ocr");
    let expected = std::fs::read_to_string(dir.join("en-paragraph.txt")).unwrap();
    let expected = expected.trim();
    let text = recognize(&dir.join("en-paragraph.png"), "eng").unwrap();
    let errors = distance(&text, expected);
    let rate = errors as f64 / expected.chars().count() as f64;
    println!("character error rate {rate:.4} ({errors} errors)");
    assert!(rate <= 0.05, "{text}");
}
