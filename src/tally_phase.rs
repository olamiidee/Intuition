use anyhow::Result;
use seda_sdk_rs::{elog, get_reveals, log, Process};

#[derive(Debug)]
struct SentimentData {
    sentiment_score: i32,  // -100 to +100
    confidence: u32,       // 0-100
    volume: u32,           // number of mentions analyzed
}

/**
 * Executes the tally phase within the SEDA network.
 * This phase aggregates the sentiment results revealed during the execution phase,
 * calculates the median sentiment value, and submits it as the final result.
 */
pub fn tally_phase() -> Result<()> {
    // Retrieve consensus reveals from the tally phase.
    let reveals = get_reveals()?;
    let mut sentiment_data: Vec<SentimentData> = Vec::new();

    // Iterate over each reveal, parse its content as sentiment data, and store it.
    for reveal in reveals {
        let reveal_bytes: [u8; 16] = match reveal.body.reveal.try_into() {
            Ok(value) => value,
            Err(_err) => {
                elog!("Reveal body could not be casted to u128");
                continue;
            }
        };

        let packed_result = u128::from_le_bytes(reveal_bytes);
        let sentiment = unpack_sentiment_result(packed_result);
        
        log!("Received sentiment: score={}, confidence={}, volume={}", 
             sentiment.sentiment_score, sentiment.confidence, sentiment.volume);

        sentiment_data.push(sentiment);
    }

    if sentiment_data.is_empty() {
        Process::error("No consensus among revealed results".as_bytes());
        return Ok(());
    }

    // Calculate the median sentiment score
    let final_sentiment = median_sentiment(&sentiment_data);
    
    // Calculate weighted average confidence and total volume
    let total_confidence = sentiment_data.iter().map(|s| s.confidence).sum::<u32>();
    let total_volume = sentiment_data.iter().map(|s| s.volume).sum::<u32>();

    // Calculate final aggregated sentiment
    let final_confidence = total_confidence / sentiment_data.len() as u32;
    let final_volume = total_volume;
    
    // Determine market sentiment signal
    let sentiment_signal = if final_sentiment >= 20 {
        "BULLISH"
    } else if final_sentiment <= -20 {
        "BEARISH"
    } else {
        "NEUTRAL"
    };
    
    log!("Final sentiment: score={}, confidence={}, volume={}, signal={}", 
         final_sentiment, final_confidence, final_volume, sentiment_signal);

    // Pack the final result
    let final_result = pack_sentiment_result(final_sentiment, final_confidence, final_volume);

    // Report the successful result in the tally phase, encoding the result as bytes.
    Process::success(&final_result.to_be_bytes());

    Ok(())
}

fn unpack_sentiment_result(packed: u128) -> SentimentData {
    let bytes = packed.to_le_bytes();
    
    let sentiment_bytes: [u8; 4] = [bytes[0], bytes[1], bytes[2], bytes[3]];
    let confidence_bytes: [u8; 4] = [bytes[4], bytes[5], bytes[6], bytes[7]];
    let volume_bytes: [u8; 4] = [bytes[8], bytes[9], bytes[10], bytes[11]];
    
    SentimentData {
        sentiment_score: i32::from_le_bytes(sentiment_bytes),
        confidence: u32::from_le_bytes(confidence_bytes),
        volume: u32::from_le_bytes(volume_bytes),
    }
}

fn pack_sentiment_result(sentiment: i32, confidence: u32, volume: u32) -> u128 {
    let sentiment_bytes = sentiment.to_le_bytes();
    let confidence_bytes = confidence.to_le_bytes();
    let volume_bytes = volume.to_le_bytes();
    
    let mut result = [0u8; 16];
    result[0..4].copy_from_slice(&sentiment_bytes);
    result[4..8].copy_from_slice(&confidence_bytes);
    result[8..12].copy_from_slice(&volume_bytes);
    
    u128::from_le_bytes(result)
}

fn median_sentiment(sentiments: &[SentimentData]) -> i32 {
    let mut scores: Vec<i32> = sentiments.iter().map(|s| s.sentiment_score).collect();
    scores.sort();
    
    let middle = scores.len() / 2;
    
    if scores.len() % 2 == 0 {
        (scores[middle - 1] + scores[middle]) / 2
    } else {
        scores[middle]
    }
}
