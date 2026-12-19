"""Run from the topic directory on Linux with GCC, glibc and GNU binutils."""
import itertools
import os
import platform
import re
import shutil
import statistics
import subprocess
import tempfile


def out(*args):
    return subprocess.check_output(args, text=True).strip()


def check_trace(name, tail):
    trace = out("./" + name)
    print(name, trace, sep="\n")
    code = out("objdump", "-d", "--disassemble=route", name)
    print(code)
    op = re.search(r"\s(callq?|bl|jmpq?|b)\s+[0-9a-f]+ <scan>", code)
    assert op and (op[1] in ("jmp", "jmpq", "b")) == tail, "inspect emitted route"
    callers = ["scan", "serve", "main"] if tail else ["scan", "route", "serve", "main"]
    frames = trace.splitlines()[:-1]
    expected = ["capture"] + callers
    assert len(frames) >= len(expected)
    for line, symbol in zip(frames, expected):
        assert f"({symbol}+0x" in line, (line, symbol)
    inline = out("addr2line", "-e", name, "-f", "-i", trace.splitlines()[-1])
    print(inline)
    if name == "stripped":
        assert "mix" not in inline
    else:
        assert inline.splitlines()[::2][:2] == ["mix", "scan"], inline


def experiment():
    if not __debug__:
        raise SystemExit("Run with Python assertions enabled")
    cpu = min(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    print(platform.machine(), platform.release(), "cpu", cpu)
    print(out("gcc", "--version").splitlines()[0], out("ldd", "--version").splitlines()[0])
    flags = "-O2 -g -rdynamic -no-pie -fasynchronous-unwind-tables".split()
    for name in ("ordinary", "omit", "tail", "walk"):
        fp = "-fomit-frame-pointer" if name == "omit" else "-fno-omit-frame-pointer"
        opt = "-foptimize-sibling-calls" if name == "tail" else "-fno-optimize-sibling-calls"
        src = "walk.c" if name == "walk" else "trace.c"
        cmd = ["gcc", *flags, fp, opt, src, "-o", name, "-ldl"]
        print(*cmd)
        subprocess.run(cmd, check=True)
        print(out("readelf", "-n", name).split("Build ID: ")[1].split()[0])
        if name != "walk":
            check_trace(name, name == "tail")
    print(out("readelf", "--debug-dump=frames-interp", "omit"))
    print(out("objdump", "-d", "--disassemble=scan", "omit"))
    print(out("ldd", "walk"))
    print(out("objdump", "-d", "--disassemble=capture", "walk"))
    out("strip", "--strip-debug", "-o", "stripped", "omit")
    sections = out("readelf", "-SW", "stripped")
    assert ".eh_frame" in sections and ".debug_info" not in sections
    check_trace("stripped", False)

    # Geometric sum modulo 2^32. Keep five extra bits before dividing by 32.
    n = 100000
    expected = (pow(33, n, 1 << 37) - 1) // 32
    times = {m: [] for m in ("none", "fp", "cfi")}
    for block, order in enumerate(list(itertools.permutations(times)) * 2):
        for mode in order:
            result, elapsed, *path = out("./walk", mode, str(n)).split()
            assert int(result) == expected
            assert path == ([] if mode == "none" else ["scan", "route", "serve", "main"])
            times[mode].append(int(elapsed) / n)
            print("trial", block, mode, n, elapsed, result, *path)
    for mode, vals in times.items():
        print("ns/capture", mode, "median/min/max", statistics.median(vals), min(vals), max(vals))

if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        for file in ("trace.c", "walk.c"):
            shutil.copyfile(file, os.path.join(folder, file))
        original = os.getcwd()
        try:
            os.chdir(folder)
            experiment()
        finally:
            os.chdir(original)
