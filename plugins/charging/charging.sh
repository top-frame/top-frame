#!/bin/sh
# Is this Mac charging another device (phone, tablet, headphones) over USB-C, how fast, how full
# the device's battery is, and what that costs the Mac's own battery. Read-only ioreg, no root.

raw=$(/usr/sbin/ioreg -r -c AppleSmartBattery -l -w0 2>/dev/null || true)

printf '%s\n' "$raw" | awk '
function rawval(key,   p, s, e) {
  p = index(all, "\"" key "\" = ")
  if (!p) return ""
  s = substr(all, p + length("\"" key "\" = "))
  e = index(s, "\n")
  if (e > 0) s = substr(s, 1, e - 1)
  sub(/[ \t\r]+$/, "", s)
  return s
}
function num(s, key,   re, m) {
  re = "\"" key "\"=[-0-9]+"
  if (match(s, re)) { m = substr(s, RSTART, RLENGTH); sub(/^.*=/, "", m); return m + 0 }
  return ""
}
function arraybody(key,   p, s, a, e, i, b) {
  p = index(all, "\"" key "\" = (")
  if (!p) return ""
  s = substr(all, p)
  e = index(s, "\n")
  if (e > 0) s = substr(s, 1, e - 1)
  a = index(s, "(")
  s = substr(s, a + 1)
  b = 0
  for (i = length(s); i >= 1; i--) if (substr(s, i, 1) == ")") { b = i; break }
  if (!b) return ""
  s = substr(s, 1, b - 1)
  gsub(/[ \t\r]/, "", s)
  return s
}
# ioreg prints signed 64-bit fields as unsigned decimal: 2^64 - n means -n.
function signed(u,   n, hi, lo) {
  if (u == "") return ""
  n = length(u)
  if (n >= 19) {
    hi = substr(u, 1, n - 9) + 0
    lo = substr(u, n - 8) + 0
    return (hi - 18446744073) * 1000000000 + (lo - 709551616)
  }
  return u + 0
}
function hm(mins,   h, m) {
  h = int(mins / 60); m = int(mins % 60)
  if (h > 0) return h "h " m "m"
  return m "m"
}
{ all = all $0 "\n" }
END {
  # The shell hands awk a line even when the registry answered nothing, so `all` is never empty:
  # what says "no data" is that no word came with it.
  if (all !~ /[[:alnum:]]/) {
    print "Charging not reported"
    print "This Mac did not report battery or USB power data."
    exit 0
  }
  have_ports = (index(all, "\"PowerOutDetails\" = (") > 0)
  # PowerOutDetails is only published while a port outputs power; FedDetails or PortControllerInfo
  # show that this Mac does report USB-PD state, so their presence (or the key itself) means an
  # absent PowerOutDetails is "nothing charging", not "this macOS cannot say".
  can_report = have_ports || index(all, "\"FedDetails\" = (") > 0 || index(all, "\"PortControllerInfo\" = (") > 0
  active = 0; totmw = 0; portrows = ""
  if (have_ports) {
    body = arraybody("PowerOutDetails")
    if (body != "") {
      n = split(body, parts, "},{")
      for (i = 1; i <= n; i++) {
        p = parts[i]
        idx = num(p, "PortIndex"); if (idx == "") idx = i
        mw = num(p, "FilteredPower"); if (mw == "" || mw + 0 <= 0) mw = num(p, "Watts"); if (mw == "") mw = 0
        cur = num(p, "Current"); if (cur == "") cur = 0
        pv = num(p, "AdapterVoltage"); if (pv == "" || pv + 0 <= 0) pv = num(p, "ConfiguredVoltage"); if (pv == "") pv = 0
        if (mw + 0 <= 0 && cur > 0 && pv > 0) mw = cur * pv / 1000
        if (mw > 0 || cur > 0) {
          active++
          totmw += mw + 0
          line = "USB-C port " idx ": " sprintf("%.1f W", (mw + 0) / 1000)
          if (pv > 0) line = line " · " sprintf("%.1f V", pv / 1000)
          if (cur > 0) line = line " · " sprintf("%.2f A", cur / 1000)
          portrows = portrows line "\n"
        }
      }
    }
  }
  # The attached device can report its own battery over USB Power Delivery.
  dsoc = ""; drem = ""; ddes = ""
  if (active > 0) {
    fbody = arraybody("FedDetails")
    if (fbody != "") {
      n = split(fbody, fparts, "},{")
      for (i = 1; i <= n; i++) {
        fs = num(fparts[i], "FedStateOfCharge")
        fd = num(fparts[i], "FedDesignCapacity")
        if ((fs != "" && fs + 0 > 0) || (fd != "" && fd + 0 > 0)) {
          dsoc = fs; drem = num(fparts[i], "FedRemainingCapacity"); ddes = fd
          break
        }
      }
    }
  }
  if (!can_report) print "Charging not reported"
  else if (active > 0) {
    t = sprintf("Charging %.1fW", totmw / 1000)
    if (dsoc != "") t = t " · " dsoc "%"
    print t
  } else print "Nothing charging"

  if (!can_report) {
    print "This macOS does not report USB port power output"
  } else if (active > 0) {
    printf "%s", portrows
    if (dsoc != "") {
      row = "Device battery: " dsoc "%"
      if (drem != "" && ddes != "" && ddes + 0 > 0) row = row " · " drem " of " ddes " mAh"
      print row
    } else print "Device battery: not reported by the device"
  } else {
    print "No USB port is outputting power to a device"
  }

  soc = rawval("CurrentCapacity"); maxc = rawval("MaxCapacity")
  pct = ""
  if (soc != "" && maxc != "" && maxc + 0 > 0) pct = sprintf("%.0f", 100 * soc / maxc)
  ext = rawval("ExternalConnected"); charging = rawval("IsCharging"); full = rawval("FullyCharged")
  mv = rawval("Voltage"); if (mv == "") mv = rawval("AppleRawBatteryVoltage")
  bd = rawval("BatteryData"); fcc = ""
  if (bd != "") fcc = num(bd, "FullChargeCapacity")
  ma = signed(rawval("Amperage")); if (ma == "") ma = signed(rawval("InstantAmperage"))
  if (pct == "") {
    print "Mac battery: not reported by this Mac"
  } else {
    if (charging == "Yes") st = "charging"
    else if (ext == "Yes") st = (full == "Yes" || pct + 0 >= 100) ? "plugged in, full" : "plugged in, not charging"
    else st = "on battery"
    print "Mac battery: " pct "% · " st
    if (st == "on battery") {
      if (ma != "" && ma + 0 < 0 && mv != "") {
        row = sprintf("Mac battery drain: %.1f W", -ma * mv / 1000000)
        if (fcc != "" && fcc + 0 > 0) row = row sprintf(" · %.1f %%/h", -ma * 100 / fcc)
        print row
      }
      tr = rawval("TimeRemaining")
      if (tr == "" || tr + 0 <= 0 || tr + 0 >= 65535) tr = rawval("AvgTimeToEmpty")
      if (tr != "" && tr + 0 > 0 && tr + 0 < 65535) print "Time left: " hm(tr + 0)
    } else if (st == "charging") {
      tf = rawval("AvgTimeToFull")
      if (tf != "" && tf + 0 > 0 && tf + 0 < 65535) print "Full in: " hm(tf + 0)
    }
  }
}'
