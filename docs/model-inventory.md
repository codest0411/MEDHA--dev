# M.E.D.H.A. Model Inventory & Licensing

M.E.D.H.A. ships **without** bundled model weights. Text-only typed commands (`write_note` literal, `open_note`, `cancel`) work immediately offline with zero downloads.

| Model ID | Role | Source Repository | License | Expected Size | Disk Req | Status |
|---|---|---|---|---|---|---|
| `qwen3-4b-instruct-q4_k_m` | Local paragraph writing & constrained intent proposal (Stage 2) | `https://huggingface.co/Qwen/Qwen3-4B-GGUF` | Apache-2.0 | ~2.60 GB | ~3.20 GB | Planned (pin revision & SHA-256 at Stage 2 release) |
| `whisper-base-multilingual` | Push-to-talk 16 kHz mono PCM voice recognition (Stage 3) | `https://github.com/ggml-org/whisper.cpp` | MIT | ~148 MB | ~256 MB | Planned (pin revision & SHA-256 at Stage 3 release) |

## Verification Policy

- Every downloaded or locally imported model file is staged to a temporary path, checked against available free disk space, and verified against its exact SHA-256 digest before atomic activation.
- Corrupt or mismatched files are blocked from activation (`M02`) and leave any previously active model intact (`M03`).
- Mutable `latest` URLs are never used as trust anchors.
