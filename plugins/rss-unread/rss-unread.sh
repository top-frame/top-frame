#!/bin/sh
# New items in one RSS or Atom feed: how many were published in the last 24 hours, and the latest
# titles. Needs "permissions": {"network": true}.
#   RSS_URL          the feed address
#   RSS_COUNT_REGEX  optional, for feeds that carry their own number: the first number matched by
#                    this Perl regex (or its first group) is shown instead
# Feeds do not know what you have read, so this counts new items, not unread ones.
set -u

say() { printf '%s\n---\n' "$1"; shift; printf '%s\n' "$@"; exit 0; }

url=${RSS_URL:-}
[ -n "$url" ] || say 'Set up News feed' 'Enter a feed address in Settings › Plugins'
case "$url" in http://* | https://*) ;; *) say 'Feed ?' 'The feed address must start with http:// or https://' ;; esac
[ -x /usr/bin/perl ] || say 'Feed ?' 'perl is missing, so the feed cannot be read'

# The program is a quoted string, not a heredoc: a heredoc needs a temp file the sandbox refuses.
# The address can hold a key, so curl gets it on standard input: arguments show up in the process list.
printf 'url = "%s"\n' "$(printf '%s' "$url" | tr -d '\r\n' | sed 's/[\\"]/\\&/g')" |
  /usr/bin/curl -q -g -sS -L --compressed --connect-timeout 3 --max-time 7 --max-filesize 5000000 -K - 2>/dev/null |
  /usr/bin/perl -CO -MTime::Local -MEncode -e '
use strict; use utf8;
my $raw = do { local $/; <STDIN> } // "";
sub out { print shift, "\n---\n", map { "$_\n" } @_; exit }
out("Feed offline", "The feed did not answer") if $raw eq "";

# The first line may name another encoding than UTF-8. What does not fit it is read as the next best;
# the last one fits anything. As in browsers, "ISO-8859-1" means its Windows variant.
my ($named) = $raw =~ /^(?:\xff\xfe|\xfe\xff)/ ? "UTF-16" : substr($raw, 0, 200) =~ /encoding=["\x27]([\w.:-]+)/;
$named = "cp1252" if ($named // "") =~ /^(iso-8859-1|latin-?1|us-ascii)$/i;
my $xml;
for ($named // "UTF-8", "UTF-8", "cp1252", "iso-8859-1") { last if defined($xml = eval { decode($_, $raw, Encode::FB_CROAK | Encode::LEAVE_SRC) }) }

sub text {
  my ($t) = @_;
  $t =~ s/<!\[CDATA\[(.*?)\]\]>/$1/gs;
  for (1, 2) {   # titles are often escaped twice
    $t =~ s{</?[a-z][^<>]*>}{}gi;
    $t =~ s/&#x([0-9a-f]+);/chr hex $1/gie; $t =~ s/&#([0-9]+);/chr $1/ge;
    $t =~ s/&lt;/</g; $t =~ s/&gt;/>/g; $t =~ s/&quot;/"/g; $t =~ s/&apos;/\x27/g; $t =~ s/&nbsp;/ /g; $t =~ s/&amp;/&/g;
  }
  $t =~ s/[\x00-\x1f\x7f-\x9f\s]+/ /g; $t =~ s/^ | $//g; $t =~ s/ \| / · /g;
  return $t;
}
sub field { my ($b, @n) = @_; for (@n) { return text($1) if $b =~ m{<$_\b[^>]*>(.*?)</$_>}is } "" }

my %mon; @mon{qw(jan feb mar apr may jun jul aug sep oct nov dec)} = 0 .. 11;
my %zone = (EST => -5, EDT => -4, CST => -6, CDT => -5, MST => -7, MDT => -6, PST => -8, PDT => -7);
sub when {
  my ($d) = @_; my @t;
  if ($d =~ /^(\d{4})-(\d\d)-(\d\d)(?:[T ](\d\d):(\d\d))?/) { @t = (0, $5 // 0, $4 // 0, $3, $2 - 1, $1) }
  elsif ($d =~ /(\d{1,2}) ([a-z]{3})[a-z]* (\d{4})(?: (\d\d):(\d\d))?/i && exists $mon{lc $2}) { @t = (0, $5 // 0, $4 // 0, $1, $mon{lc $2}, $3) }
  else { return }
  my $at = eval { timegm(@t) } or return;
  if ($d =~ /\d\d:\d\d\S* ?([+-])(\d\d):?(\d\d)$/) { $at -= ($1 eq "-" ? -1 : 1) * ($2 * 3600 + $3 * 60) }
  elsif ($d =~ / ([A-Z]{3})$/ && $zone{$1}) { $at -= $zone{$1} * 3600 }
  return $at;
}

my $count;
if (my $re = $ENV{RSS_COUNT_REGEX}) {
  $re = eval { qr/$re/ } or out("Feed ?", "The number to look for is not a valid regular expression");
  ($count) = ($1 // $&) =~ /(\d+)/ if $xml =~ $re;
}
my @items;
while ($xml =~ m{<(item|entry)\b[^>]*>(.*?)</\1>}gis) {
  my $b = $2;
  my $title = field($b, "title") || "(no title)";
  my ($link) = $b =~ m{<link\b(?=[^>]*\bhref="([^"]+)")(?![^>]*\brel="(?!alternate))[^>]*>}is;
  $link = $link ? text($link) : field($b, "link");
  push @items, [$title, $link, when(field($b, qw(pubDate published updated dc:date)))];
}
@items or defined $count or out($xml =~ /<(rss|feed|rdf:RDF)\b/i ? ("No news", "The feed is empty") : ("Feed ?", "That address is not an RSS or Atom feed"));
@items = sort { ($b->[2] // 0) <=> ($a->[2] // 0) } @items;

my $dated = grep { $_->[2] } @items;
my $new = grep { $_->[2] && $_->[2] > time - 86400 } @items;
my ($name) = $xml =~ m{^(.*?)<(?:item|entry)\b}is; $name = field($name // $xml, "title");
print defined $count ? "Feed $count" : $dated ? ($new ? "$new new" : "No news") : @items . " items", "\n---\n";
print "$name\n" if $name;
print "$new in the last 24 hours\n" if $dated;
for my $i (grep { $_ } @items[0 .. 9]) {
  my @t = $i->[2] ? localtime $i->[2] : ();
  my $day = @t ? sprintf(" · %d %s", $t[3], (qw(Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec))[$t[4]]) : "";
  my $title = length $i->[0] > 90 ? substr($i->[0], 0, 89) . "…" : $i->[0];
  print $title, $day, ($i->[1] =~ m{^https?://\S+$} ? " | href=$i->[1]" : ""), "\n";
}'
exit 0
