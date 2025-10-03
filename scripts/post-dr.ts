import { PostDataRequestInput, Signer, buildSigningConfig, postAndAwaitDataRequest } from '@seda-protocol/dev-tools';

async function main() {
    // Use the deployed sentiment tracker oracle program ID
    const ORACLE_PROGRAM_ID = '3d04fccf9aa6b8e2ad9d8c702e733c307f164edcb391ca1019839a64bf67ada2';
    
    if (!process.env.SEDA_RPC_ENDPOINT) {
        console.log('Setting default RPC endpoint for devnet...');
        process.env.SEDA_RPC_ENDPOINT = 'https://rpc.devnet.seda.xyz';
    }

    // Takes the mnemonic from the .env file (SEDA_MNEMONIC and SEDA_RPC_ENDPOINT)
    const signingConfig = buildSigningConfig({});
    const signer = await Signer.fromPartial(signingConfig);

    console.log('Testing Sentiment Tracker Oracle with ETH...');
    console.log('Oracle Program ID:', ORACLE_PROGRAM_ID);
    console.log('Posting and waiting for a result, this may take a little while..');

    const dataRequestInput: PostDataRequestInput = {
        consensusOptions: {
            method: 'none'
        },
        execProgramId: ORACLE_PROGRAM_ID,
        execInputs: Buffer.from('ETH'), // Test with Ethereum sentiment
        tallyInputs: Buffer.from([]),
        memo: Buffer.from('Sentiment Tracker Test - ' + new Date().toISOString()),
    };

    const result = await postAndAwaitDataRequest(signer, dataRequestInput, {});
    const explorerLink = process.env.SEDA_EXPLORER_URL ? process.env.SEDA_EXPLORER_URL + `/data-requests/${result.drId}/${result.drBlockHeight}` : "https://explorer.devnet.seda.xyz/data-requests/" + result.drId + "/" + result.drBlockHeight;

    console.log('\n🎉 Sentiment Tracker Oracle Test Results:');
    console.table({
        ...result,
        blockTimestamp: result.blockTimestamp ? result.blockTimestamp.toISOString() : '',
        explorerLink
    });
    
    // Analyze the result
    console.log('\n🔍 Result Analysis:');
    console.log(`Exit Code: ${result.exitCode}`);
    console.log(`Consensus: ${result.consensus}`);
    console.log(`Result (hex): ${result.result}`);
    console.log(`Result (UTF8): ${result.resultAsUtf8}`);
    
    if (result.exitCode !== 0) {
        console.log('❌ Oracle execution failed. This might be due to:');
        console.log('- Network connectivity issues');
        console.log('- API rate limiting');
        console.log('- Invalid consensus configuration');
        console.log('- Oracle program errors');
    }
    
    console.log('\n📊 Sentiment Data:');
    if (result.result && result.result.length >= 16 && result.exitCode === 0) {
        const resultBuffer = Buffer.from(result.result);
        
        // Debug: Show the raw bytes
        console.log(`Raw bytes: ${resultBuffer.toString('hex')}`);
        
        // The data is packed as: [sentiment(4)][confidence(4)][volume(4)][padding(4)]
        // Using little-endian format
        const sentiment = resultBuffer.readInt32LE(0);
        const confidence = resultBuffer.readUInt32LE(4);
        const volume = resultBuffer.readUInt32LE(8);
        
        console.log(`Sentiment Score: ${sentiment} (-100 to +100)`);
        console.log(`Confidence: ${confidence}%`);
        console.log(`Volume: ${volume} mentions analyzed`);
        
        // Determine sentiment signal
        let sentimentSignal = "NEUTRAL";
        if (sentiment >= 20) {
            sentimentSignal = "BULLISH";
        } else if (sentiment <= -20) {
            sentimentSignal = "BEARISH";
        }
        
        console.log(`📈 Sentiment Signal: ${sentimentSignal}`);
    } else {
        console.log('❌ Could not parse sentiment data - execution may have failed');
    }
}

main().catch(console.error);