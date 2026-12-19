# stt-eval — speech recognition on the owner's voice (T35.4)

`phrases.json` holds 30 Russian phrases. Record each as a 16-bit PCM WAV file (any rate, mono or stereo), name them `01.wav` … `30.wav` in the order of the list, and keep the folder outside the repository.

Start the recognition server of an installed AI package by hand (use a test copy of the folder, not the files of a running Aisana):

```
whisper-server.exe -m <ai>\models\ggml-large-v3-turbo-q5_0.bin --host 127.0.0.1 --port 8093 -t 6
```

Then:

```
node tools/stt-eval/run.mjs --dir <folder with the recordings> --port 8093
```

The output is a table (said, heard, word errors), the number of phrases heard exactly and the word error rate. No run has been made yet.

The agent also gives the recognition a short prompt with frequent command words (`Table::stt_prompt`); this tool does not, so it measures the model on its own.
