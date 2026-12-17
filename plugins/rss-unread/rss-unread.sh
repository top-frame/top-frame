#!/bin/sh
# Item count and the latest titles for one RSS 2.0 or Atom feed.
# Needs "permissions": {"network": true}; the URL comes from $RSS_URL.
#
# Most feeds do not publish an unread count, so this shows the item count and says so in a row.
# $RSS_COUNT_REGEX is the escape hatch: set it to a regex with one capture group and the first
# number in that group is shown as the count instead (for a feed that embeds a real total).
#
# Parsing is perl, which ships with macOS and is on the plugin PATH; a missing perl is an honest row.
set -u

feed_url=${RSS_URL:-}

if [ -z "$feed_url" ]; then
  printf 'Feed ?\n'
  printf -- '---\n'
  printf 'set RSS_URL in plugin settings\n'
  exit 0
fi
case "$feed_url" in
  http://*|https://*) ;;
  *) printf 'Feed ?\n'; printf -- '---\n'; printf 'RSS_URL must be an http(s) address, not "%s"\n' "$feed_url"; exit 0 ;;
esac

if [ ! -x /usr/bin/perl ]; then
  printf 'Feed ?\n'
  printf -- '---\n'
  printf 'perl is missing, so the feed cannot be parsed\n'
  exit 0
fi

feed=$(/usr/bin/curl -q -sS -L --connect-timeout 3 --max-time 6 "$feed_url" 2>/dev/null) || feed=""
if [ -z "$feed" ]; then
  printf 'Feed offline\n'
  printf -- '---\n'
  printf 'URL: %s\n' "$feed_url"
  printf 'The feed did not answer (offline, DNS blocked, or a bad URL)\n'
  exit 0
fi

# The program is a plain single-quoted string, not a heredoc: bash backs a heredoc with a temp file
# and the sandbox does not let a plugin write one, so a heredoc fails with "cannot create temp file".
perl_program='
use strict;
use warnings;

my $xml = do { local $/; <STDIN> };
$xml = "" unless defined $xml;

sub clean {
  my $t = shift;
  $t =~ s{<!\[CDATA\[(.*?)\]\]>}{$1}gs;
  $t =~ s{<[^>]*>}{}g;
  $t =~ s/&lt;/</g;
  $t =~ s/&gt;/>/g;
  $t =~ s/&quot;/"/g;
  $t =~ s/&apos;/\x27/g;
  # Numeric entities: the common typographic ones become ASCII, the rest only below U+0100 so the
  # output stays plain UTF-8 bytes without a wide-character warning from perl.
  my %ent = (8216 => "\x27", 8217 => "\x27", 8220 => "\x22", 8221 => "\x22", 8211 => "-", 8212 => "-", 8230 => "...", 160 => " ");
  $t =~ s/&#x([0-9A-Fa-f]+);/do { my $c = hex($1); exists $ent{$c} ? $ent{$c} : ($c < 256 ? chr($c) : "") }/ge;
  $t =~ s/&#([0-9]+);/do { my $c = $1; exists $ent{$c} ? $ent{$c} : ($c < 256 ? chr($c) : "") }/ge;
  $t =~ s/&amp;/&/g;
  $t =~ s/[\x00-\x1f\x7f]+/ /g;
  $t =~ s/\s+/ /g;
  $t =~ s/^ //;
  $t =~ s/ $//;
  return $t;
}

sub field {
  my ($blk, @names) = @_;
  for my $n (@names) {
    return clean($1) if $blk =~ m{<$n\b[^>]*>(.*?)</$n>}is;
  }
  return "";
}

sub short_date {
  my $d = shift;
  return "" if $d eq "";
  return "$1-$2-$3" if $d =~ /(\d{4})-(\d{2})-(\d{2})/;
  return "$1 $2 $3" if $d =~ /(\d{1,2}) ([A-Za-z]{3}) (\d{4})/;
  return substr($d, 0, 16);
}

sub link_of {
  my $blk = shift;
  return clean($1) if $blk =~ m{<link\b[^>]*>(.*?)</link>}is;
  return $1 if $blk =~ m{<link\b[^>]*\shref="([^"]+)"}is;
  return "";
}

if (defined $ENV{RSS_COUNT_REGEX} && $ENV{RSS_COUNT_REGEX} ne "") {
  my $re = eval { qr/$ENV{RSS_COUNT_REGEX}/ };
  if ($re && $xml =~ $re) {
    my $n = (defined $1 && $1 ne "") ? $1 : $&;
    $n =~ s/[^0-9]//g;
    print "count\t$n\n" if $n ne "";
  }
}

# A feed, and not an error page, must open with one of these.
my $feedish = ($xml =~ m{<(?:rss|feed|channel)\b}i) ? 1 : 0;
my $openers = () = ($xml =~ m{<(?:item|entry)\b}gi);

my @blocks;
while ($xml =~ m{<item\b[^>]*>(.*?)</item>}gis) { push @blocks, $1; }
while ($xml =~ m{<entry\b[^>]*>(.*?)</entry>}gis) { push @blocks, $1; }

print "meta\t$feedish\t$openers\t" . scalar(@blocks) . "\n";

my $shown = 0;
for my $b (@blocks) {
  my $title = field($b, qw(title));
  next if $title eq "";
  $title =~ s/ \| / · /g;              # a literal " | " would split the row into two fields
  my $date = short_date(field($b, qw(pubDate published updated date)));
  my $link = link_of($b);
  print "item\t$date\t$link\t$title\n";
  $shown++;
  last if $shown >= 8;
}
'

parsed=$(printf '%s' "$feed" | /usr/bin/perl -e "$perl_program" 2>/dev/null) || parsed=""

if [ -z "$parsed" ]; then
  printf 'Feed ?\n'
  printf -- '---\n'
  printf 'URL: %s\n' "$feed_url"
  printf 'The feed could not be parsed (malformed XML?)\n'
  exit 0
fi

printf '%s\n' "$parsed" | /usr/bin/awk -F '\t' '
  BEGIN { url = ENVIRON["RSS_URL"]; gsub(/ \| /, " · ", url); kind = ""; total = ""; i = 0 }
  $1 == "count" { kind = "regex"; total = $2; next }
  $1 == "meta"  { feedish = $2; openers = $3; entries = $4; next }
  $1 == "item"  { i++; date[i] = $2; link[i] = $3; title[i] = $4; next }
  END {
    if (kind == "") {
      if (feedish != 1) {
        print "Feed ?"
        print "---"
        printf "URL: %s\n", url
        print "That address did not return an RSS or Atom feed"
        exit
      }
      if (entries == 0 && openers > 0) {
        print "Feed ?"
        print "---"
        printf "URL: %s\n", url
        print "The feed has items the parser could not read (malformed XML?)"
        exit
      }
      total = entries
    }
    if (total == 0) {
      print "Feed 0"
      print "---"
      printf "URL: %s\n", url
      print "The feed reports no items"
      exit
    }
    printf "Feed %d\n", total
    print "---"
    if (kind == "regex")
      printf "Items: %d (read from RSS_COUNT_REGEX)\n", total
    else
      printf "Recent items: %d (this feed does not expose an unread count)\n", total
    for (j = 1; j <= i; j++) {
      line = title[j]
      if (date[j] != "") line = line " · " date[j]
      if (link[j] ~ /^https?:\/\/[^ ]*$/) line = line " | href=" link[j]
      print line
    }
  }
'
exit 0
