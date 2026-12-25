#!/bin/sh
# Tonight's moon, computed on this Mac. No network.
# Full and new moons after Meeus, "Astronomical Algorithms", chapters 48 and 49: right to a few minutes.
set -u

now=$(/bin/date +%s)
set -- $(awk -v now="$now" '
  function rad(d) { return (d - 360 * int(d / 360)) * 0.017453292519943295 }
  # The new moon (k is a whole number) or full moon (k ends in .5) number k since January 2000, in seconds.
  function moon(k,   c, e, m, l, f, o, full, day) {
    c = k / 1236.85; e = 1 - 0.002516 * c - 0.0000074 * c * c
    m = rad(2.5534 + 29.1053567 * k); l = rad(201.5643 + 385.81693528 * k + 0.0107582 * c * c)
    f = rad(160.7108 + 390.67050284 * k - 0.0016118 * c * c); o = rad(124.7746 - 1.56375588 * k)
    full = k != int(k)
    day = 2451550.09766 + 29.530588861 * k + 0.00015437 * c * c
    day += (full ? -0.40614 : -0.4072) * sin(l) + (full ? 0.17302 : 0.17241) * e * sin(m) + 0.01608 * sin(2 * l) + 0.0104 * sin(2 * f)
    day += 0.00739 * e * sin(l - m) - 0.00515 * e * sin(l + m) + 0.00208 * e * e * sin(2 * m) - 0.00111 * sin(l - 2 * f)
    day += -0.00057 * sin(l + 2 * f) + 0.00056 * e * sin(2 * l + m) - 0.00042 * sin(3 * l) + 0.00042 * e * sin(m + 2 * f)
    day += 0.00038 * e * sin(m - 2 * f) - 0.00024 * e * sin(2 * l - m) - 0.00017 * sin(o)
    return (day - 2440587.5) * 86400 - 70   # the clock is about 70 seconds behind the time of the sky
  }
  function after(half,   k) {
    k = int((now - 947182440) / 2551443) - 2 + half
    while (moon(k) <= now) k++
    return moon(k)
  }
  BEGIN {
    c = (now / 86400 - 10957.5) / 36525
    d = 297.8501921 + 445267.1114034 * c; m = rad(357.5291092 + 35999.0502909 * c); l = rad(134.9633964 + 477198.8675055 * c)
    # How far the moon is ahead of the sun: 0 = new, 180 = full.
    ahead = d + 6.289 * sin(l) - 2.1 * sin(m) + 1.274 * sin(2 * rad(d) - l) + 0.658 * sin(2 * rad(d)) + 0.214 * sin(2 * l) + 0.11 * sin(rad(d))
    ahead -= 360 * int(ahead / 360); if (ahead < 0) ahead += 360
    printf "%d %.0f %d %d", int(ahead / 45 + 0.5) % 8, 50 * (1 - cos(rad(ahead))), after(0), after(0.5)
  }')
case "$1" in
  0) name='New moon' ;; 1) name='Waxing crescent' ;; 2) name='First quarter' ;; 3) name='Waxing gibbous' ;;
  4) name='Full moon' ;; 5) name='Waning gibbous' ;; 6) name='Last quarter' ;; *) name='Waning crescent' ;;
esac
printf '%s\n---\n' "$name"
printf '%s%% lit\n' "$2"
printf 'Next full moon: %s\n' "$(/bin/date -r "$4" '+%a %d %b, %H:%M')"
printf 'Next new moon: %s\n' "$(/bin/date -r "$3" '+%a %d %b, %H:%M')"
exit 0
