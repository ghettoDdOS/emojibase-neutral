use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use tokio::fs;

const OUTPUT_DIR: &str = "dist";
const BASE_URL: &str = "https://cdn.jsdelivr.net/npm/emojibase-data@latest";
const RESTRICTED_PATH: &str = "src/restricted.json";
const SUPPORTED_LANGUAGES: &[&str; 5] = &["ru", "en", "es", "fr", "de"];

#[derive(Serialize, Deserialize)]
struct Emoji {
    hexcode: String,

    #[serde(flatten)]
    other: serde_json::Value,
}

#[tokio::main]
async fn main() -> Result<()> {
    println!("Загрузка restricted.json...");

    let restricted_content = fs::read_to_string(RESTRICTED_PATH).await?;
    let restricted: Vec<Emoji> = serde_json::from_str(&restricted_content)?;

    let restricted_hexcodes: HashSet<String> = restricted.into_iter().map(|e| e.hexcode).collect();

    println!("Загружено {} запрещенных эмодзи", restricted_hexcodes.len());

    if fs::metadata(OUTPUT_DIR).await.is_ok() {
        fs::remove_dir_all(OUTPUT_DIR).await?;
        println!("Очищена директория {}", OUTPUT_DIR);
    }

    for lang in SUPPORTED_LANGUAGES {
        match process_language(lang, &restricted_hexcodes).await {
            Ok(_) => println!("✓ Успешно обработан язык: {}", lang),
            Err(e) => eprintln!("✗ Ошибка при обработке языка {}: {}", lang, e),
        }
    }

    Ok(())
}

async fn process_language(lang: &str, restricted_hexcodes: &HashSet<String>) -> Result<()> {
    let url = format!("{}/{}/data.json", BASE_URL, lang);

    println!("  Загрузка данных для {}...", lang);

    let client = reqwest::Client::new();
    let response = client.get(&url).send().await?;

    if !response.status().is_success() {
        anyhow::bail!("HTTP ошибка: {}", response.status());
    }

    let data: Vec<Emoji> = response.json().await?;
    println!("  Загружено {} эмодзи", data.len());

    let filtered: Vec<Emoji> = data
        .into_iter()
        .filter(|emoji| !restricted_hexcodes.contains(&emoji.hexcode))
        .collect();

    println!("  После фильтрации: {} эмодзи", filtered.len());

    let output_lang_dir = format!("{}/{}", OUTPUT_DIR, lang);
    fs::create_dir_all(&output_lang_dir).await?;

    let minified = serde_json::to_string(&filtered)?;

    let output_file_path = format!("{}/data.json", output_lang_dir);
    fs::write(&output_file_path, minified).await?;

    println!("  Сохранено в {}", output_file_path);

    let messages_url = format!("{}/{}/messages.json", BASE_URL, lang);

    println!("  Загрузка messages.json для {}...", lang);
    let messages_response = client.get(&messages_url).send().await?;

    if !messages_response.status().is_success() {
        anyhow::bail!("HTTP ошибка: {}", messages_response.status());
    }

    let messages_data = messages_response.text().await?;
    let messages_path = format!("{}/messages.json", output_lang_dir);
    fs::write(&messages_path, messages_data).await?;
    println!("  Сохранено в {}", messages_path);

    Ok(())
}
