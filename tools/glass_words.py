#!/usr/bin/env python3
"""Puts the words LiquidGlass knows where CLIP has them (apps/rustcord/src/ui/glass/eyes.rs).

    glass_words.py MODEL_FOLDER    (text_model_quantized.onnx and tokenizer.json of Xenova/clip-vit-base-patch32)

Reads apps/rustcord/assets/glass/words.txt (group, tab, word) and writes words.bin
beside it: 512 signed bytes a word. Needs numpy, onnxruntime and tokenizers before 1.0.
"""
import pathlib, sys
import numpy as np, onnxruntime, tokenizers

folder, here = pathlib.Path(sys.argv[1]), pathlib.Path(__file__).parent.parent / "apps/rustcord/assets/glass"
tokens = tokenizers.Tokenizer.from_file(str(folder / "tokenizer.json"))
model = onnxruntime.InferenceSession(str(folder / "text_model_quantized.onnx"))
SAID = ["a picture of {}", "{}", "a profile picture of {}", "a drawing of {}", "{} aesthetic"]
out = b""
for line in (here / "words.txt").read_text().splitlines():
    word, sum_ = line.split("\t")[1], np.zeros(512)
    for said in SAID:
        ids = np.array([tokens.encode(said.format(word)).ids], "int64")
        v = model.run(None, {"input_ids": ids})[0][0]
        sum_ += v / np.linalg.norm(v)
    out += np.round(sum_ / np.abs(sum_).max() * 127).astype("int8").tobytes()
(here / "words.bin").write_bytes(out)
