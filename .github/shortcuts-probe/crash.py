"""Prints why the newest programs called Actions or Plain crashed."""
import glob, json, os, sys
since = float(sys.argv[1])
for f in sorted(glob.glob(os.path.expanduser("~/Library/Logs/DiagnosticReports/*.ips")) + glob.glob("/Library/Logs/DiagnosticReports/*.ips"), key=os.path.getmtime):
    if os.path.getmtime(f) < since or not os.path.basename(f).startswith(("Actions", "Plain")):
        continue
    d = json.loads(open(f).read().split("\n", 1)[1])
    print("  CRASH", os.path.basename(f), d.get("exception"), d.get("termination"), "asi:", json.dumps(d.get("asi")), d.get("ktriageinfo", ""))
    images = d["usedImages"]
    for t in d["threads"]:
        if t.get("triggered"):
            for fr in t["frames"][:14]:
                print("   ", images[fr["imageIndex"]].get("name"), fr.get("symbol"), fr.get("symbolLocation"))
