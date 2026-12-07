"""Run against a freshly built JM-Orgue executable with an isolated profile."""
import json
from pathlib import Path
import sys
import tempfile
import time

from console_texture_background_test import Child
from maak_codm_koppeltest import main as generate
from organ_project_background_test import project_for
from organ_project_multisource_background_test import prepare


def main(exe):
    with tempfile.TemporaryDirectory(prefix="jm-source-import-") as folder:
        root = Path(folder)
        packages = root / "library"
        generate(str(packages))
        # A protected-format entry alongside playable WAVs must not reject the set.
        sample = next(packages.rglob("*.wav"))
        (sample.parent / "099-extra.hbw").write_bytes(b"fixture")
        profile = root / "profile"
        profile.mkdir()
        source = root / "separate" / "large.XML"
        source.parent.mkdir()
        original = packages / "OrganDefinitions" / "Koppel.CustomOrgan_Hauptwerk_xml"
        custom = source.parent / "custom.xml"
        custom.write_bytes(original.read_bytes())
        native_defs, native_roots, _ = prepare(root)
        source.write_bytes(native_defs[0].read_bytes())
        with source.open("ab") as stream:
            for _ in range(65):
                stream.write(b" " * (1024 * 1024))
        (profile / "import_pakketroot.json").write_text(json.dumps({
            str(source): str(native_roots[0]), str(custom): str(packages)}))
        target = root / "saved.jmorgan"
        child = Child(exe, profile, root / "run.log")
        try:
            partial = child.api("/project/source", {"path": str(custom)})
            assert partial["stops"] and any("onleesbare samples" in w for w in partial["warnings"])
            invalid = source.parent / "invalid.xml"
            invalid.write_text("<unrelated/>")
            failure = child.api("/project/source", {"path": str(invalid)}, expected=400)
            assert "invalid.xml" in str(failure) and "bytes:" in str(failure)
            catalog = child.api("/project/source", {"path": str(source)}, timeout=120)
            stop = catalog["stops"][0]
            print("Source bytes:", source.stat().st_size, "catalog stops:", len(catalog["stops"]))
            project = project_for([source, custom], [catalog, partial])
            project["sources"][1]["tuning_policy"] = "auto"
            project["stops"] = [project["stops"][0], project["stops"][2]]
            project["stops"][0]["source_stop_id"] = stop["id"]
            project["stops"][1]["source_stop_id"] = partial["stops"][0]["id"]
            project["stops"][1]["division_id"] = 1
            project["divisions"][0].update(first_midi_note=36, key_count=61)
            child.api("/project/save", {"path": str(target), "project": project}, timeout=120)
            saved = json.loads(target.read_text(encoding="utf-8"))
            assert (target.parent / saved["sources"][0]["package_root"]).resolve() == native_roots[0]
        finally:
            child.stop()
        # Existing projects can lack a stored package_root, too.
        saved["sources"][0]["package_root"] = None
        target.write_text(json.dumps(saved), encoding="utf-8")
        child = Child(exe, profile, root / "restart.log")
        try:
            child.api("/load_organ", {"path": str(target)}, timeout=120)
            organ = child.api("/organ")
            division = next(d for d in organ["divisions"] if d["stops"])
            assert len(division["stops"]) == 2
            for index, stop in enumerate(division["stops"]):
                child.api("/panic", {})
                child.api("/stops/set", {"ids": [stop["id"]]})
                child.api("/record/start", {"path": str(root / f"output-{index}.wav")})
                note = child.api("/notes/69/on?velocity=100", {})
                assert note["voices_triggered"] >= 1
                time.sleep(0.7)
                child.api("/notes/69/off", {})
                recorded = child.api("/record/stop", {})
                assert recorded["rms"] > 0.00001, recorded
                print("Reopened project, stop", stop["id"], "RMS:", recorded["rms"])
        finally:
            child.stop()


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
