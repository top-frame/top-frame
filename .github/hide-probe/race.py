"""A switch goes on and an allow-list goes up right after: is the icon there when the list has ended? And: how many fit?"""
import subprocess, sys, time
sys.argv = sys.argv[:1]
from probe import App, COLOURS, bar, build, phase, say, sh
import probe


def look(name):
    probe.N += 1
    return sh(["./look", "shots", f"{probe.N:03}-{name}"]).rsplit("from left: ", 1)[-1]


def main():
    say(sh("sw_vers")); build()
    a, b, c = [App(l, f"Race{l.upper()}", f"x.{l}", "/Applications", "status", "") for l in "abc"]
    for x in (a, b, c): x.make(); x.start(); time.sleep(1)
    time.sleep(33); say("start:", look("start"))
    for title, allowed in (("the list allows it", "x.a,x.b"), ("the list does not allow it", "x.b")):
        phase(title)
        for ms in (0, 60, 150, 300, 700):
            got = []
            for k in range(3):
                sh(["./prefs", "set", "x.a", "0"]); time.sleep(.9)
                steps = ["run ./prefs set x.a 1 > /dev/null", f"wait {ms}", f"on x 0,1,2,3,4,5,6,7,8 {allowed}", "wait 1300", "run ./look shots during > during.txt", "off x", "wait 1500"]
                sh(["./assess", *steps]); during = open("during.txt").read().rsplit("from left: ", 1)[-1].split(" ")[0].strip()
                got.append(f"{during or '-'} then {look('after').split(' ')[0]}")
            say(f"  {ms:3} ms: " + "; ".join(got) + ("" if all("a" in g.split("then")[1] for g in got) else "   <-- a is GONE"))
    phase("how many icons fit")
    more = App("d", "Many", "x.many", "/Applications", "status", "", ProbeMore=" ".join(COLOURS[l] for l in "efghij")); more.make(); more.start(); time.sleep(5); say("  ten icons, shown:", look("ten"))


main()
