import { afterEach, describe, it, expect, mock } from "bun:test";
import { file } from "bun";
import { testOracleProgramExecution, testOracleProgramTally } from "@seda-protocol/dev-tools"
import { BigNumber } from 'bignumber.js'

const WASM_PATH = "target/wasm32-wasip1/release-wasm/oracle-program.wasm";

const fetchMock = mock();

afterEach(() => {
  fetchMock.mockRestore();
});

describe("data request execution", () => {
  it("should aggregate sentiment results from different APIs", async () => {
    // Create a more comprehensive mock that logs what URLs are being called
    fetchMock.mockImplementation((url) => {
      console.log("Mock fetch called with URL:", url.toString());
      
      if (url.host === "www.reddit.com") {
        console.log("Returning Reddit mock response");
        return new Response(JSON.stringify({
          data: {
            children: [
              {
                data: {
                  title: "Bitcoin is bullish and going to the moon!",
                  selftext: "Great news for BTC holders",
                  score: 100
                }
              },
              {
                data: {
                  title: "BTC showing strong growth",
                  selftext: "Positive momentum continues",
                  score: 50
                }
              }
            ]
          }
        }));
      }
      
      if (url.host === "newsapi.org") {
        console.log("Returning News API mock response");
        return new Response(JSON.stringify({
          articles: [
            {
              title: "Bitcoin adoption increases globally",
              description: "Positive developments in crypto space"
            },
            {
              title: "BTC gains momentum",
              description: "Strong performance continues"
            }
          ]
        }));
      }

      console.log("Unknown URL, returning error response");
      return new Response('Unknown request', { status: 404 });
    });

    const oracleProgram = await file(WASM_PATH).arrayBuffer();

    const vmResult = await testOracleProgramExecution(
      Buffer.from(oracleProgram),
      Buffer.from("BTC"),
      fetchMock
    );

    console.log("VM Result:", vmResult);
    expect(vmResult.exitCode).toBe(0);
    
    // Unpack the sentiment result - the VM result is already in the correct format
    const resultBytes = Buffer.from(vmResult.result);
    console.log("Result bytes:", resultBytes);
    const sentiment = resultBytes.readInt32LE(0);
    const confidence = resultBytes.readUInt32LE(4);
    const volume = resultBytes.readUInt32LE(8);
    
    console.log("Unpacked result:", { sentiment, confidence, volume });
    
    // Should be positive sentiment due to bullish keywords
    expect(sentiment).toBeGreaterThan(0);
    expect(confidence).toBeGreaterThan(0);
    expect(volume).toBeGreaterThan(0);
  });

  it('should tally sentiment results correctly', async () => {
    const oracleProgram = await file(WASM_PATH).arrayBuffer();

    // Create mock sentiment results (positive sentiment, high confidence, good volume)
    const sentiment1 = 75;  // Positive sentiment
    const confidence1 = 80;
    const volume1 = 100;
    
    const sentiment2 = 60;  // Also positive
    const confidence2 = 70;
    const volume2 = 80;
    
    // Pack the results
    const buffer1 = Buffer.alloc(16);
    buffer1.writeInt32LE(sentiment1, 0);
    buffer1.writeUInt32LE(confidence1, 4);
    buffer1.writeUInt32LE(volume1, 8);
    
    const buffer2 = Buffer.alloc(16);
    buffer2.writeInt32LE(sentiment2, 0);
    buffer2.writeUInt32LE(confidence2, 4);
    buffer2.writeUInt32LE(volume2, 8);

    const vmResult = await testOracleProgramTally(
      Buffer.from(oracleProgram), 
      Buffer.from('tally-inputs'), 
      [
        {
          exitCode: 0,
          gasUsed: 0,
          inConsensus: true,
          result: buffer1,
        },
        {
          exitCode: 0,
          gasUsed: 0,
          inConsensus: true,
          result: buffer2,
        }
      ]
    );

    console.log("Tally VM Result:", vmResult);
    expect(vmResult.exitCode).toBe(0);
    
    // Unpack the final result - tally phase uses big-endian format
    const resultBytes = Buffer.from(vmResult.result);
    console.log("Tally result bytes:", resultBytes);
    const finalSentiment = resultBytes.readInt32BE(12); // Sentiment is at the end
    const finalConfidence = resultBytes.readUInt32BE(8); // Confidence is before sentiment
    const finalVolume = resultBytes.readUInt32BE(4); // Volume is before confidence
    
    console.log("Tally unpacked result:", { finalSentiment, finalConfidence, finalVolume });
    
    // Median of 75 and 60 should be 67
    expect(finalSentiment).toBe(67);
    // Average confidence should be 75
    expect(finalConfidence).toBe(75);
    // Total volume should be 180
    expect(finalVolume).toBe(180);
  });
});
