# Prints the vocabulary (the dump, docs/dump_format.md); with --hash its FNV-1a 64 instead. It requires the static
# library's program itself, so what it prints is the vocabulary the library derives (its entry is linked in unused).
require "../src/crymbleui_host/static_entry"

if ARGV.includes?("--hash")
  puts "%016x" % CrymbleUIHost::Vocabulary.hash
else
  print CrymbleUIHost::Vocabulary.dump
end
