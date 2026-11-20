"""Stage the frozen FLEURS projection, sandbox SONAR, and grade fixed predictions."""

from argparse import ArgumentParser
import csv
from hashlib import file_digest, sha256
from importlib.util import module_from_spec, spec_from_file_location
from io import BytesIO
import json
from pathlib import Path
import subprocess
import tarfile
from time import monotonic
import unicodedata
import wave

HERE = Path(__file__).resolve().parent
SPEC = spec_from_file_location("violet_offline", HERE.parents[1] / "local-benchmarks/run.py")
OFFLINE = module_from_spec(SPEC)
SPEC.loader.exec_module(OFFLINE)
FLEURS_METADATA = "74c046239374deeb60fa63f258f907388093a32bcaa3140965f70ef05c79f7ca"
FLEURS_AUDIO = "d9c2e37b41aacd41bc283554a0a82b5476b36887049774ecb2819dcaaa55a356"
SPEECH_ENCODER = "d3b2e96463fa3bce0bf4e957f9aac0c882e1b4dd7a6d2f8c8b9cc1f157af3e66"
SHARED_DECODER = "20bcd4703962910c6e3c24be99082ec29f1fef6af2c0b1cf527a4cd705486aa0"
TOKENIZER = "14bb8dfb35c0ffdea7bc01e56cea38b9e3d5efcdcb9c251d6b40538e1aab555a"
ARMS = ("original", "reversed")


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def check(path, expected):
    if digest(path) != expected:
        raise ValueError(f"unexpected source identity: {path.name}")


def write_json(path, value):
    OFFLINE.write_new(
        path, (json.dumps(value, ensure_ascii=False, allow_nan=False, indent=2) + "\n").encode()
    )


def select(source):
    metadata = source / "fleurs-test.tsv"
    check(metadata, FLEURS_METADATA)
    rows = {}
    with metadata.open(newline="") as stream:
        for ordinal, row in enumerate(csv.reader(stream, delimiter="\t", quoting=csv.QUOTE_NONE)):
            if len(row) != 7 or not row[0].isdigit() or not row[1].endswith(".wav"):
                raise ValueError("unknown official FLEURS metadata shape")
            if row[0] not in rows:
                rows[row[0]] = (ordinal, row)
            if len(rows) == 8:
                break
    if len(rows) != 8:
        raise ValueError("missing required distinct FLEURS sentence roots")
    return list(rows.values())


def prepare(source, product):
    archive = source / "fleurs-test.tar.gz"
    check(archive, FLEURS_AUDIO)
    selected = select(source)
    audio = product / "audio"
    audio.mkdir(mode=0o700)
    for arm in ARMS:
        (audio / arm).mkdir(mode=0o700)
    rows = {}
    wanted = {f"test/{row[1]}": index for index, (_, row) in enumerate(selected)}
    with tarfile.open(archive, "r|gz") as stream:
        for member in stream:
            if member.name not in wanted:
                continue
            index = wanted.pop(member.name)
            ordinal, metadata = selected[index]
            if not member.isfile() or not 0 < member.size <= 2_000_000:
                raise ValueError("unexpected original WAV member")
            raw = stream.extractfile(member).read()
            with wave.open(BytesIO(raw)) as original:
                shape = original.getparams()
                if (shape.nchannels != 1 or shape.framerate != 16_000
                        or shape.nframes != int(metadata[5]) or shape.comptype != "NONE"):
                    raise ValueError("FLEURS waveform differs from declared rate, channel, or frame count")
                pcm = original.readframes(shape.nframes)
            width = shape.sampwidth
            if len(pcm) != shape.nframes * width:
                raise ValueError("invalid waveform duration")
            frames = [pcm[offset:offset + width] for offset in range(0, len(pcm), width)]
            reversed_pcm = b"".join(reversed(frames))
            if reversed_pcm == pcm or b"".join(reversed([
                reversed_pcm[offset:offset + width] for offset in range(0, len(reversed_pcm), width)
            ])) != pcm:
                raise ValueError("degenerate or inexact waveform reversal")
            original_path = audio / "original" / f"{index:03}.wav"
            reversed_path = audio / "reversed" / f"{index:03}.wav"
            OFFLINE.write_new(original_path, raw)
            with reversed_path.open("xb") as target, wave.open(target, "wb") as output:
                output.setparams(shape)
                output.writeframes(reversed_pcm)
            reversed_path.chmod(0o400)
            rows[index] = {
                "ordinal": ordinal, "source_sentence_id": metadata[0], "member": member.name,
                "speaker_gender_field": metadata[6], "sample_rate": shape.framerate,
                "sample_width": width, "frames": shape.nframes, "seconds": shape.nframes / shape.framerate,
                "original_sha256": digest(original_path), "reversed_sha256": digest(reversed_path),
                "original_pcm_sha256": sha256(pcm).hexdigest(),
                "reversed_pcm_sha256": sha256(reversed_pcm).hexdigest(),
            }
            if not wanted:
                break
    if wanted or len({row["original_pcm_sha256"] for row in rows.values()}) != 8:
        raise ValueError("missing or duplicate source waveform")
    write_json(product / "panel.json", {"rows": [rows[index] for index in range(8)]})


def native(source, shared, product, stage):
    venv = shared / "venv"
    runtime = (venv / "bin/python").resolve(strict=True)
    mounts = [
        (runtime, "/runtime/python/bin/python3.12"),
        (runtime.parent.parent / "lib", "/runtime/python/lib"),
        (venv / "lib/python3.12/site-packages", "/runtime/packages"),
        (venv / "lib/libtbb.so.12", "/runtime/vendor/libtbb.so.12"),
        (Path("/usr/lib64"), "/lib64"),
        (HERE / "native.py", "/candidate/native.py"),
        (HERE / "cards", "/cards"),
    ]
    if stage == "encode":
        assets = [(source / "sonar_speech_encoder_eng.pt", SPEECH_ENCODER)]
        for arm in ARMS:
            directory = product / "audio" / arm
            mounts.append((directory, f"/audio/{arm}"))
        payload = {arm: [f"/audio/{arm}/{index:03}.wav" for index in range(8)] for arm in ARMS}
    else:
        assets = [
            (shared / "source/sonar_text_decoder.pt", SHARED_DECODER),
            (shared / "source/sentencepiece.source.256000.model", TOKENIZER),
        ]
        encoded = json.loads((product / "encode.json").read_bytes())["arms"]
        payload = {arm: encoded[arm]["vectors"] for arm in ARMS}
    for path, identity in assets:
        check(path, identity)
        mounts.append((path, f"/weights/{path.name}"))

    environment = {
        "PYTHONHOME": "/runtime/python", "PYTHONPATH": "/runtime/packages",
        "HOME": "/out", "PYTHONDONTWRITEBYTECODE": "1", "PYTHONNOUSERSITE": "1",
        "HF_HUB_OFFLINE": "1", "TRANSFORMERS_OFFLINE": "1", "HF_HOME": "/out",
        "LANG": "C.UTF-8", "FAIRSEQ2_USER_ASSET_DIR": "/cards", "FAIRSEQ2_CACHE_DIR": "/out",
        "LD_LIBRARY_PATH": "/runtime/vendor:/runtime/packages/torch/lib:/lib64",
        "OMP_NUM_THREADS": "4", "MKL_NUM_THREADS": "4", "TOKENIZERS_PARALLELISM": "false",
    }
    command = ["/runtime/python/bin/python3.12", "-s", "/candidate/native.py", stage]
    argv = OFFLINE.sandbox_argv(command, mounts, environment=environment, dev_null=True)
    argv[1:1] = ["--dev-bind", "/dev/urandom", "/dev/urandom", "--proc", "/proc"]
    started = monotonic()
    request = json.dumps(payload, ensure_ascii=False).encode()
    with (product / f"{stage}.stderr").open("xb") as stderr:
        completed = subprocess.run(argv, input=request, stdout=subprocess.PIPE, stderr=stderr,
                                   timeout=360, env={})
    if completed.returncode or len(completed.stdout) > 131_072:
        raise RuntimeError(f"SONAR {stage} failed; view retained stderr")
    result = json.loads(completed.stdout)
    result["phase_wall_seconds"] = monotonic() - started
    result["input_sha256"] = sha256(request).hexdigest()
    result["assets"] = {path.name: identity for path, identity in assets}
    write_json(product / f"{stage}.json", result)


def normalize(text):
    text = unicodedata.normalize("NFKC", text).casefold()
    return "".join(c if c.isalnum() else " " for c in text).split()


def grade(source, product):
    import editdistance
    from sacrebleu.metrics import CHRF

    predictions = product / "decode.json"
    if predictions.stat().st_mode & 0o222:
        raise ValueError("prediction file must be frozen before grading")
    selected = select(source)
    panel = json.loads((product / "panel.json").read_bytes())["rows"]
    if [(item["ordinal"], item["source_sentence_id"]) for item in panel] != [
        (ordinal, row[0]) for ordinal, row in selected
    ]:
        raise ValueError("grading order differs from frozen projection")
    refs = [row[2] for _, row in selected]
    ref_words = [normalize(ref) for ref in refs]
    denominator = sum(map(len, ref_words))
    output = json.loads(predictions.read_bytes())["arms"]
    output["blank"] = [""] * 8
    output["permuted_intact"] = output["original"][1:] + output["original"][:1]
    scores = {}
    scorer = CHRF(word_order=2)
    for arm, hypotheses in output.items():
        errors = [editdistance.eval(normalize(hyp), ref)
                  for hyp, ref in zip(hypotheses, ref_words, strict=True)]
        scores[arm] = {
            "word_errors": sum(errors), "reference_words": denominator,
            "wer_percent": 100 * sum(errors) / denominator, "per_row_word_errors": errors,
            "corpus_chrfpp": scorer.corpus_score(hypotheses, [refs]).score,
            "exact_raw": sum(hyp == ref for hyp, ref in zip(hypotheses, refs, strict=True)),
        }
    write_json(product / "grade.json", {
        "predictions_sha256": digest(predictions), "rows": len(refs), "scores": scores,
    })


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("shared", type=Path)
    parser.add_argument("product", type=Path)
    parser.add_argument("stage", choices=("prepare", "encode", "decode", "grade"))
    args = parser.parse_args()
    if args.stage == "prepare":
        args.product.mkdir(mode=0o700)
        prepare(args.source, args.product)
    elif args.stage == "grade":
        grade(args.source, args.product)
    else:
        native(args.source, args.shared, args.product, args.stage)


if __name__ == "__main__":
    main()
