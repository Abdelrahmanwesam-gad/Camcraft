//! Each job of the reviews posts byte for byte the S and F words of `main`, or it is held and names
//! the two materials. `jobs_on_main.txt` is the output of this file on a build of `main`:
//! `cargo test -p camcraft-app --test files_s stock_one_piece::table -- --nocapture`, its JOB lines.
//! Provenance: our own tests.

use super::{jobs, oracle};

/// One line for a job: its name and the words, or the refusal.
fn line(name: &str, posts: &Result<String, String>) -> String {
    match posts {
        Ok(words) => format!("{name} | {words}"),
        Err(why) => format!("{name} | HELD {}", why.replace('\n', " ")),
    }
}

/// A number for the whole text of a program.
fn sum(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

#[test]
fn each_job_of_the_reviews_posts_as_on_main_or_is_held() {
    let main: Vec<&str> = include_str!("jobs_on_main.txt").lines().collect();
    let (mut wrong, mut held, mut same) = (Vec::new(), 0, 0);
    let jobs = jobs::all();
    let names: Vec<&str> = jobs.iter().map(|(n, _)| n.as_str()).collect();
    for (name, d) in &jobs {
        let program = d.program();
        println!("SUM {name} | {}", program.as_ref().map_or(0, |text| sum(text)));
        let posts = program.map(|text| super::doc::words(&text));
        println!("JOB {}", line(name, &posts));
        let pairs = oracle::pairs(d);
        println!("PAIR {name} | {pairs:?}");
        if pairs.is_empty() {
            same += 1;
            if !main.contains(&line(name, &posts).as_str()) {
                wrong.push(format!("not as main: {}", line(name, &posts)));
            }
            continue;
        }
        held += 1;
        let ways = |why: &str| why.contains("one piece, two materials: ") && why.contains("Mild steel") && why.contains("Brass") && why.contains(" - state ");
        let names_both = |why: &str| pairs.iter().all(|(s, of)| why.contains(s.as_str()) && why.contains(of.as_str()));
        if !posts.as_ref().is_err_and(|why| ways(why) && names_both(why)) {
            wrong.push(format!("not held for {pairs:?}: {}", line(name, &posts)));
        }
    }
    println!("held {held}, as main {same}");
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(main.len(), names.len(), "a job without a line of main: {names:#?}");
    assert!(held >= 10 && same >= 20, "held {held}, as main {same}");
}
