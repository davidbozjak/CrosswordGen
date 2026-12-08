mod crossword;
mod entry;
mod random_provider;
mod crossword_printer;
mod html_generator;
mod crossword_eval;
mod helpers;
mod clue_fetcher;
mod config;
mod macros;

use crossword::Crossword;
use config::Config;
use entry::Entry;
use random_provider::DefaultRandomProvider;
use serde::Deserialize;
use std::fs;
use std::collections::HashSet;
use reqwest::blocking::get;

fn main() {
    let config = Config::load();

    // get size of the crossword from the command line or use the default size of 12x12
    let max_puzzle_size: u8 = std::env::args().nth(1).and_then(|s| s.parse::<u8>().ok()).unwrap_or(12);

    println!("Generating crossword of size {}x{}", max_puzzle_size, max_puzzle_size);

    let entries_apiresult = get_data(&config);

    if entries_apiresult.is_err()
    {
        print!("API error, end");
        return;
    }

    let mut entries = entries_apiresult.unwrap();

    entries.retain(|w| {
        let key = w.get_key();
        let invalid = helpers::contains_numbers(&key) || helpers::contains_special_characters(&key) || helpers::contains_spaces(&key);

        if invalid {
            debug_panic_warn!("Key '{}' does not meet the requirements, skipping", key);
        }

        !invalid
    });

    // generate 5 solutions and keep only the best one
    let mut best_crossword: Option<Crossword> = None;
    let mut best_score: f32 = 0.0;

    for _ in 0..5 {
        let crossword = Crossword::generate(max_puzzle_size, max_puzzle_size, entries.clone(), & mut DefaultRandomProvider::new());

        let score = crossword_eval::get_crossword_fitness(&crossword);

        println!("Score: {}", score);

        if score > best_score {
            best_score = score;
            best_crossword = Some(crossword);
        }
    }
    
    if let Some(best) = & mut best_crossword {
        crossword_printer::print(&best);
        
        let mut generated_clues:Vec<Entry> = Vec::new();

        let mut all_missing_words = HashSet::<String>::new();
        let mut ignored_words = HashSet::<String>::new();

        // fill the missing words, one at a time

        loop {
            let missing_words = helpers::get_missing_words(&best);
            
            if missing_words.len() == 0 {
                break;
            } 
            
            if missing_words.iter().all(|w|ignored_words.contains(w)) {
                // all were previously ignored, so we can't do anything more
                break;
            }

            all_missing_words.extend(missing_words.iter().cloned());

            for missing_word in missing_words.iter() {
                if ignored_words.contains(missing_word) {
                    continue;
                }
            
                if let Ok(clue) = clue_fetcher::get_clue(missing_word.clone(), &config) {
                    let added = best.try_add_entry(&clue);
                    
                    if added {
                        generated_clues.push(clue);
                        break;  // break the for loop to regenerate missing_words, as the crossword has changed now
                    }
                    else {
                        debug_panic_warn!("Failed to add (key: '{}', clue: '{}'), unexpected how this can happen. To investigate", clue.get_key(), clue.get_clue());
                        break;
                    }
                }
                else {
                    println!("No clue could be generated for '{}', expected to be rare - investigate?", missing_word);
                    ignored_words.insert(missing_word.clone());
                }
            }
        }

        println!("Missing words: {:?}", all_missing_words);
        let _ = fs::write("output/missing_words.txt", all_missing_words.iter().cloned().collect::<Vec<_>>().join("\n") + "\n");

        best.set_display_numbers();

        crossword_printer::print(&best);

        let _ = fs::write("output/index.html", html_generator::generate_crossword_html(&best, &generated_clues, &config) + "\n");

        
    }
    else {
        println!("No crossword could be generated, end");
    }
}


fn get_data(config:&Config) -> Result<Vec<Entry>, Box<dyn std::error::Error>> {
    let mut fetch_from_api: bool = false;

    #[cfg(not(debug_assertions))]
    {
        fetch_from_api = true;
    }

    if fetch_from_api {
        get_api_data(&config)
    }
    else {
        let entries = [
            Entry::new("danes".to_string(), "pred jutri".to_string(), None),
            Entry::new("spore".to_string(), "hyped video game from the '00s".to_string(), None),
            Entry::new("vladar".to_string(), "oblast".to_string(), None),
            Entry::new("prosim".to_string(), "obratno kot hvala".to_string(), None),
            Entry::new("mir".to_string(), "obratno kot vojna".to_string(), None),
            Entry::new("vlak".to_string(), "boljse kot avto in letalo".to_string(), None),
            Entry::new("oblak".to_string(), "pojavi se takrat ko dezuje".to_string(), None),
            Entry::new("luna".to_string(), "polna enkrat vsakih 28 dni".to_string(), None),
            Entry::new("urnik".to_string(), "velika tabela casov".to_string(), None)
        ].to_vec();
        return  Ok(entries);
    }
}

fn get_api_data(config:&Config) -> Result<Vec<Entry>, Box<dyn std::error::Error>> {
    #[derive(Debug, Deserialize)]
    struct RawApiEntry {
        key: String,
        clue: String,
        ai_gen_confidence: Option<u32>
    }
    
    let results: Vec<RawApiEntry> = get(&config.clue_get_api)?.json()?;

    let entries:Vec<Entry> = results.into_iter().map(|e| Entry::new(e.key, e.clue, e.ai_gen_confidence)).collect();

    Ok(entries)
}
