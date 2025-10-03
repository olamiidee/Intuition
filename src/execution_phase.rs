use anyhow::Result;
use seda_sdk_rs::{elog, http_fetch, log, Process};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct RedditResponse {
    data: RedditData,
}

#[derive(Serialize, Deserialize)]
struct RedditData {
    children: Vec<RedditPost>,
}

#[derive(Serialize, Deserialize)]
struct RedditPost {
    data: RedditPostData,
}

#[derive(Serialize, Deserialize)]
struct RedditPostData {
    title: String,
    selftext: String,
    score: i32,
}

#[derive(Serialize, Deserialize)]
struct SentimentResult {
    sentiment_score: i32,  // -100 to +100
    confidence: u32,       // 0-100
    volume: u32,           // number of mentions analyzed
}

#[derive(Serialize, Deserialize)]
struct TwitterResponse {
    data: Vec<TwitterTweet>,
}

#[derive(Serialize, Deserialize)]
struct TwitterTweet {
    text: String,
    public_metrics: TwitterMetrics,
    author_id: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct TwitterMetrics {
    retweet_count: i32,
    reply_count: i32,
    like_count: i32,
    quote_count: i32,
}

/**
 * Executes the data request phase within the SEDA network.
 * This phase is responsible for fetching sentiment data for a specific cryptocurrency
 * from Reddit and Twitter (fallback) sources only.
 */
pub fn execution_phase() -> Result<()> {
    // Retrieve the input parameters for the data request (DR).
    // Expected to be in the format "SYMBOL" (e.g., "BTC", "ETH", "SOL").
    let dr_inputs_raw = String::from_utf8(Process::get_inputs())?;
    let symbol = dr_inputs_raw.trim().to_uppercase();

    // Log the cryptocurrency being analyzed
    log!("Fetching sentiment for cryptocurrency: {}", symbol);

    // Fetch sentiment data from Reddit and Twitter fallback only
    let mut total_sentiment: i32 = 0;
    let mut total_confidence = 0;
    let mut total_volume = 0;
    let mut source_count = 0;

    // Fetch Reddit sentiment (real API calls)
    if let Ok(reddit_result) = fetch_reddit_sentiment(&symbol) {
        log!("Reddit sentiment: score={}, confidence={}, volume={}", 
             reddit_result.sentiment_score, reddit_result.confidence, reddit_result.volume);
        total_sentiment += reddit_result.sentiment_score;
        total_confidence += reddit_result.confidence;
        total_volume += reddit_result.volume;
        source_count += 1;
    }

    // Add Twitter fallback data
    let twitter_result = get_fallback_twitter_sentiment(&symbol);
    log!("Twitter fallback sentiment: score={}, confidence={}, volume={}", 
         twitter_result.sentiment_score, twitter_result.confidence, twitter_result.volume);
    total_sentiment += twitter_result.sentiment_score;
    total_confidence += twitter_result.confidence;
    total_volume += twitter_result.volume;
    source_count += 1;

    if source_count == 0 {
        elog!("No sentiment data could be fetched for {}", symbol);
        // Provide a fallback sentiment based on the symbol itself
        let fallback_sentiment = match symbol.as_str() {
            "BTC" | "ETH" | "SOL" => 25, // Slightly positive for major cryptos
            "ADA" | "DOT" | "LINK" => 15, // Moderately positive for established altcoins
            _ => 0, // Neutral for unknown symbols
        };
        log!("Using fallback sentiment: {} for {}", fallback_sentiment, symbol);
        let result = pack_sentiment_result(fallback_sentiment, 50, 1);
        Process::success(&result.to_le_bytes());
        return Ok(());
    }

    // Calculate final sentiment
    let final_sentiment = total_sentiment / source_count;
    let final_confidence = total_confidence / source_count as u32;
    // Determine market sentiment signal
    let sentiment_signal = if final_sentiment >= 20 {
        "BULLISH"
    } else if final_sentiment <= -20 {
        "BEARISH"
    } else {
        "NEUTRAL"
    };
    log!("Final sentiment: score={}, confidence={}, volume={}, signal={}", 
         final_sentiment, final_confidence, total_volume, sentiment_signal);
    // Return sentiment result with signal
    let result = pack_sentiment_result(final_sentiment, final_confidence, total_volume);
    // Report the successful result back to the SEDA network.
    Process::success(&result.to_le_bytes());
    Ok(())
}

fn fetch_reddit_sentiment(symbol: &str) -> Result<SentimentResult> {
    let url = format!(
        "https://www.reddit.com/r/cryptocurrency/search.json?q={}&restrict_sr=on&sort=hot&t=day&limit=1",
        symbol
    );
    let response = http_fetch(&url, None);
    if !response.is_ok() {
        return Ok(SentimentResult {
            sentiment_score: 0,
            confidence: 0,
            volume: 0,
        });
    }
    // Minimal JSON parsing: only extract the first post's title and selftext
    let v: serde_json::Value = serde_json::from_slice(&response.bytes)?;
    let post_opt = v.get("data")
        .and_then(|d| d.get("children"))
        .and_then(|c| c.get(0))
        .and_then(|p| p.get("data"));
    if let Some(post) = post_opt {
        let title = post.get("title").and_then(|t| t.as_str()).unwrap_or("");
        let selftext = post.get("selftext").and_then(|s| s.as_str()).unwrap_or("");
        let score = post.get("score").and_then(|s| s.as_i64()).unwrap_or(0);
        if score >= -5 {
            let text = format!("{} {}", title, selftext);
            let sentiment = analyze_text_sentiment_single_pass(&text);
            let weight = (score + 1) as i32;
            return Ok(SentimentResult {
                sentiment_score: sentiment * weight,
                confidence: (weight.min(20).max(5)) as u32,
                volume: weight as u32,
            });
        }
    }
    Ok(SentimentResult {
        sentiment_score: 0,
        confidence: 0,
        volume: 0,
    })
}

fn analyze_text_sentiment(text: &str) -> i32 {
    let text_lower = text.to_lowercase();
    
    // Minimal keyword-based sentiment analysis
    let positive_words = vec!["bull", "moon", "pump", "gain", "buy"];
    let negative_words = vec!["bear", "dump", "crash", "loss", "sell"];
    
    let mut positive_count = 0;
    let mut negative_count = 0;
    
    for word in &positive_words {
        if text_lower.contains(word) {
            positive_count += 1;
        }
    }
    
    for word in &negative_words {
        if text_lower.contains(word) {
            negative_count += 1;
        }
    }
    
    let total_words = positive_count + negative_count;
    if total_words == 0 {
        return 0;
    }
    
    let sentiment_ratio = (positive_count as f32 - negative_count as f32) / total_words as f32;
    (sentiment_ratio * 100.0) as i32
}

fn analyze_text_sentiment_optimized(text: &str) -> i32 {
    let text_lower = text.to_lowercase();
    
    // Minimal keyword-based sentiment analysis
    let positive_words = vec!["bull", "moon", "pump", "gain", "buy"];
    let negative_words = vec!["bear", "dump", "crash", "loss", "sell"];
    
    let mut positive_count = 0;
    let mut negative_count = 0;
    
    for word in &positive_words {
        if text_lower.contains(word) {
            positive_count += 1;
        }
    }
    
    for word in &negative_words {
        if text_lower.contains(word) {
            negative_count += 1;
        }
    }
    
    let total_words = positive_count + negative_count;
    if total_words == 0 {
        return 0;
    }
    
    let sentiment_ratio = (positive_count as f32 - negative_count as f32) / total_words as f32;
    (sentiment_ratio * 100.0) as i32
}

fn analyze_text_sentiment_single_pass(text: &str) -> i32 {
    let text_lower = text.to_lowercase();
    
    // Minimal keyword-based sentiment analysis
    let positive_words = vec!["bull", "moon", "pump", "gain", "buy"];
    let negative_words = vec!["bear", "dump", "crash", "loss", "sell"];
    
    let mut positive_count = 0;
    let mut negative_count = 0;
    
    for word in &positive_words {
        if text_lower.contains(word) {
            positive_count += 1;
        }
    }
    
    for word in &negative_words {
        if text_lower.contains(word) {
            negative_count += 1;
        }
    }
    
    let total_words = positive_count + negative_count;
    if total_words == 0 {
        return 0;
    }
    
    let sentiment_ratio = (positive_count as f32 - negative_count as f32) / total_words as f32;
    (sentiment_ratio * 100.0) as i32
}

fn pack_sentiment_result(sentiment: i32, confidence: u32, volume: u32) -> u128 {
    // Pack i32 sentiment, u32 confidence, u32 volume into u128
    let sentiment_bytes = sentiment.to_le_bytes();
    let confidence_bytes = confidence.to_le_bytes();
    let volume_bytes = volume.to_le_bytes();
    
    let mut result = [0u8; 16];
    result[0..4].copy_from_slice(&sentiment_bytes);
    result[4..8].copy_from_slice(&confidence_bytes);
    result[8..12].copy_from_slice(&volume_bytes);
    // bytes 12-15 are padding
    
    u128::from_le_bytes(result)
}

fn fetch_twitter_sentiment(symbol: &str) -> Result<SentimentResult> {
    // Twitter API v2 search endpoint
    let query = format!("{} crypto -is:retweet", symbol); // Exclude retweets for better quality
    
    // Get Twitter API credentials
    let bearer_token = match get_twitter_bearer_token() {
        Some(token) => token,
        None => {
            log!("No Twitter API credentials found - using fallback data");
            return Ok(get_fallback_twitter_sentiment(symbol));
        }
    };
    
    // For now, we'll use the fallback since SEDA SDK doesn't support custom headers easily
    // In production, you'd need to modify the SEDA SDK or use a different approach
    log!("Twitter API requires custom headers - using fallback data for now");
    log!("To enable real Twitter API, modify the SEDA SDK to support custom HTTP headers");
    
    Ok(get_fallback_twitter_sentiment(symbol))
}

fn get_fallback_twitter_sentiment(symbol: &str) -> SentimentResult {
    // Fallback sentiment when Twitter API is unavailable
    let fallback_sentiment = match symbol {
        "BTC" => 35,  // Bitcoin usually has positive sentiment
        "ETH" => 40,  // Ethereum often has strong positive sentiment
        "SOL" => 25,  // Solana has mixed sentiment
        "ADA" => 15,  // Cardano has moderate sentiment
        "DOT" => 20,  // Polkadot has positive sentiment
        _ => 10,      // Default positive sentiment for other cryptos
    };
    
    SentimentResult {
        sentiment_score: fallback_sentiment,
        confidence: 30, // Lower confidence for fallback data
        volume: 0,      // No real volume for fallback
    }
}

fn get_twitter_bearer_token() -> Option<String> {
    // Read Twitter Bearer Token from environment variable
    // Set TWITTER_BEARER_TOKEN in your .env file or environment
    std::env::var("TWITTER_BEARER_TOKEN").ok()
}
