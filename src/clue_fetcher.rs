use crate::config::Config;
use crate::entry::Entry;

use reqwest::blocking::Client;
use serde_json::json;
use serde::Serialize;
use serde::Deserialize;

#[derive(Debug, Serialize, Deserialize)]
struct AIGeneratedClue {
    clue: String,
    difficulty: u32,
    source_strength: u32,
    cleverness: u32,
    swedishness: u32,
}

pub fn get_clue(answer:String, config: &Config) -> Result<Entry, Box<dyn std::error::Error>> {
    let mut fetch_from_api: bool = false;

    #[cfg(not(debug_assertions))]
    {
        fetch_from_api = true;
    }

    if fetch_from_api {
        get_ai_clue(answer, &config)
    }
    else {
        Ok(Entry::new(answer, "Placeholder clue".to_string(), Some(80)))
    }
}

fn get_ai_clue(answer:String, config: &Config) -> Result<Entry, Box<dyn std::error::Error>> {
    let endpoint = &config.ai_gen_url;
    let api_key = &config.ai_gen_key;

    let url = format!(
        "{}/chat/completions",
        endpoint
    );

    let example_clue = AIGeneratedClue { 
        clue: "Placeholder clue".to_string(),
        difficulty: 50,
        source_strength: 60,
        cleverness: 70,
        swedishness: 80
    };

    let schema_example = format!("{}", serde_json::to_string_pretty(&example_clue).unwrap());

    let body = json!({
        "model": "gpt-6-luna",
        "messages": [
            {
                "role": "system",
                "content": "You are a masterfull crossword designer designed to output JSON with human readable text in Swedish. Always generate clue text in Swedish. Use natural Swedish and avoid direct translations from English."
            },
            {
                "role": "user",
                "content": format!("Generate 5 or more short clues in the swedish language to which the response is a swedish word/term. The answer is: '{answer}'.")
            },
            {
                "role": "user",
                "content": "Like on other crossword puzzles, the clue can lead to a swedish word or term or phrase. Try to find some kind of a connection to real Earth or fictional characters, objects or locations. Be creative and consider try to find sources in science, sci-fi, comic books, books, TV, movies or popular culture. You can also choose to interpret it as a word or phrase in another language than swedish, however in those cases always indicate which language in the clue."
            },
            {
                "role": "user",
                "content": "If you choose to interpret the answer as several words squeezed together without a space indicate that in the clue."
            },
            {
                "role": "user",
                "content": "Never include the answer itself in the clue you generate."
            },
            {
                "role": "user",
                "content": format!("Rate each of your clues on 4 categories: 'difficulty', 'source_strength', 'cleverness', and 'swedishness'. Generate a confidence score for each category on the range of 0-100 signaling how good and understandable the clue is to a normal swedish speaker. Schema: '{schema_example}'")
            },
            {
                "role": "assistant",
                "content": "Human-reviewed accepted crossword clues have the following characteristics:

                    - They are concise and direct.
                    - They usually describe a fact, definition, abbreviation, symbol, code, translation, or well-known concept.
                    - They do not rely on storytelling or long explanations.
                    - They include humor or cleverness in the clue, but avoid being too obscure or confusing.
                    - They tend to be understood by a typical Swedish speaker.
                    - They prefer objective descriptions over subjective associations.
                    - When referencing another language, they explicitly indicate the language.
                    - When referencing abbreviations, symbols, country codes, domain names, airport codes, chemical symbols, or technical terms, clearly indicate the category.
                    - Use natural Swedish crossword style.
                    - Avoid revealing the answer directly or repeating parts of the answer.

                    Generate clues similar in style and difficulty to the human-approved examples."
            },
            {
                "role": "assistant",
                "content": "Here are a few examples of human-reviewed accepted crossword clues:

                    - Answer: 'Na' Clue: Kemisk förkortning för natrium
                    - Answer: 'AAL' Clue: Vad ål heter på tyska
                    - Answer: 'UA' Clue: Ukrainas landsdomän på internet
                    - Answer: 'OBL' Clue: Förkortning för obligatorisk, ofta i en kursplan
                    - Answer: 'EGO' Clue: Latinets ord för ”jag”
                    - Answer: 'NES' Clue: Nintendos klassiska 8-bitarskonsol (förkortning)
                    - Answer: 'DYN' Clue: Vindformad kulle av sand
                    - Answer: 'TY' Clue: Gammaldags ord för eftersom

                    Use these examples as a guide to generate your own clues but try not to 'overfit' to them."
            },
            {
                "role": "assistant",
                "content": "Try to avoid using 'algorhimic clues', clues where the user can get to the result simply by following an instruction. Examples of this pattern are 
                   - numbers that lead to a clue (examples: 'den femte bokstaven i alfabetet' or 'den tredje bokstaven i alfabetet följd av femte bokstaven i alfabetet') or 
                   - direct abrivitaions (examples: 'förkortning av European Union' or 'förkortning av  United Nations') or
                   - concatinations of unrelated words (examples: 'företag som gör billar följd av ABC utan mellanslag' or 'skriv A G T R utan mellanslag')
                   
                   Instead, try to find a more natural and human-like way to describe the answer."
            }
        ]
    });

    let json_response: serde_json::Value = Client::new()
        .post(url)
        .header("api-key", api_key)
        .json(&body)
        .send()?
        .json()?;

    let json_content = json_response["choices"][0]["message"]["content"].as_str().unwrap();

    let mut results: Vec<AIGeneratedClue> =
        serde_json::from_str(&json_content)?;

    results.sort_by_key(|w| get_avg_confidence_score(w));

    let best = &results.last().unwrap();

    Ok(Entry::new(answer, best.clue.clone(), Some(get_avg_confidence_score(best))))
}

fn get_avg_confidence_score(clue: &AIGeneratedClue) -> u32 {
    (get_distance_from_target_on_scale(clue.difficulty, 60) + clue.source_strength + clue.cleverness + clue.swedishness) / 4
}

fn get_distance_from_target_on_scale(value: u32, target: u32) -> u32 {
    let distance = value.abs_diff(target);
    let ratio = distance as f32 / target as f32;
    let inverted = 1.0 - ratio;
    let scaled = (inverted * 100.0).round() as u32;
    scaled
}

#[cfg(test)]
mod tests {
    use crate::entry::Entry;
    
    use super::*;

    #[cfg(feature = "prompt_test-manual")]
    #[test]
    fn test_ai_propt() {
        let config = Config::load();
        let answer = "lia".to_string();
        let entry = get_ai_clue(answer, &config).unwrap();

        println!("answer: {}, clue: {}, confidence: {}", entry.get_key(), entry.get_clue(), entry.get_confidence());

        assert!(!entry.get_clue().is_empty());
    }
}