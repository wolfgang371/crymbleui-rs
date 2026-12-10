require "./spec_helper"
require "./support/kinds"

# The spec's vocabulary written by the encoder from its dump, inside its `frame`, and replayed
private def kinds_app(&inside : Enc::Ui -> Nil) : {KindsSpec::App, Enc::Foreign(Nil)}
  f = Enc::Foreign(Nil).new(nil) do |ui, _|
    ui.using(KindsSpec.dump) { ui.el("frame") { inside.call(ui) } }
  end
  KindsSpec.log.clear
  app = KindsSpec::App.new(f)
  CrymbleUI::Testing::Driver.new(app, 300, 200)
  {app, f}
end

private REQUIRED = {
  "s" => "zwölf ✓", "i" => -40, "u" => 200_u8, "f" => -2.5, "b" => true, "e" => KindsSpec::Mode::C.value,
  "fl" => (KindsSpec::Edge::Top | KindsSpec::Edge::Bottom).value, "c" => [10_u8, 20_u8, 30_u8, 40_u8] of Enc::V,
  "p" => [5, "pt", false] of Enc::V, "sp" => 1500.milliseconds, "as_" => ["a", "", "c"] of Enc::V,
  "ap" => [[1, "x", true] of Enc::V, [2, "y", false] of Enc::V] of Enc::V, "aa" => [[1, 2] of Enc::V, [] of Enc::V, [3] of Enc::V] of Enc::V,
} of String => Enc::V

private REQUIRED_SEEN = {"zwölf ✓", -40, 200_u8, -2.5, true, KindsSpec::Mode::C, KindsSpec::Edge::Top | KindsSpec::Edge::Bottom,
                         CrymbleUI::Color.new(10_u8, 20_u8, 30_u8, 40_u8), KindsSpec::Pt.new(5, "pt", false), 1500.milliseconds,
                         ["a", "", "c"], [KindsSpec::Pt.new(1, "x", true), KindsSpec::Pt.new(2, "y", false)],
                         [[1, 2], Array(Int32).new, [3]]}.inspect

describe "the derivation, over the spec's owners" do
  it "dumps every kind, the flags enum, the struct with its default and constant, skips and omits with reasons" do
    d = KindsSpec::Vocabulary.dump
    d.should match /\nstruct KindsSpecPt x:i32 label:str on:bool=true\n(?!  const)/ # its constant has a string field: not listed
    d.should contain "enum KindsSpecMode A=3 B=7 C=-2\n"
    d.should contain "flags KindsSpecEdge Top=1 Left=2 Bottom=4 None=0 All=7\n"
    d.should match /call element \d+ every cb\(i32,str\) Text\n  arg s str req\n/
    d.should contain "  arg fl enum:KindsSpecEdge req\n"
    d.should contain "  arg sp span req\n  arg as_ arr:str req\n  arg ap arr:struct:KindsSpecPt req\n  arg aa arr:arr:i32 req\n"
    d.should contain "  arg oarr opt:arr:f64 opt nil\n"
    d.should contain "  arg dep i32 opt i + 1\n"
    d.should contain "holder children VStack\n  arg id opt:str opt nil\n  arg tag opt:enum:KindsSpecMode opt nil\n"
    d.should match /call element \d+ rows ret:arr:arr:el RecursiveGrid\n/
    d.should contain "  arg on_change opt:cb(str,enum:KindsSpecMode) opt nil\n"
    d.should contain "omitting none Text\n  arg n i32 opt 1\n  omit h (Hash(String,String)|Nil) opt Hash(String, String) has no wire kind\n"
    d.should contain "needs_hash none Text h: Hash(String, String) has no wire kind\n  omit h Hash(String,String) req Hash(String, String) has no wire kind\n"
    d.should contain "no_return_type none - declares no return type\n  arg n i32 req\n"
    d.should contain "not_a_widget none Int32 returns Int32, not a widget\n"
    d.should contain "call query 0 echo none opt:arr:struct:KindsSpecPt\n  arg p struct:KindsSpecPt req\n  arg modes arr:enum:KindsSpecMode req\n  arg sp opt:span opt nil\n"
    d.should contain "KindsSpecPt.moved none struct:KindsSpecPt\n  arg self struct:KindsSpecPt req\n  arg by i32 opt 1\n"
    offered = KindsSpec.dump.ops.to_h { |o| {o.name, o.offered} }
    offered.should eq({"frame" => true, "cell" => true, "lamp" => true, "bright_lamp" => true, "every" => true, "holder" => true, "rows" => true,
                       "with_proc" => true, "omitting" => true, "needs_hash" => false, "no_return_type" => false,
                       "not_a_widget" => false, "partial_block" => false, "echo" => true, "flags_of" => true,
                       "reversed" => true, "blob_size" => true, "blob_of" => true, "outer_of" => true, "tied" => true,
                       "twice" => false, "shadow" => false, "partial" => true, "partial_n" => false, "partials" => true,
                       "holder_of" => true, "holder_n" => false, "theme_of" => true, "theme_named" => false,
                       "defaults_of" => true, "cycle_a" => false, "cycle_b" => false, "ring" => false,
                       "selfish" => false, "referrer" => false, "worded" => true, "maybe" => true, "on_stash" => true,
                       "note" => false, "on_tick" => false, "on_mark" => false, "partial_frame" => false,
                       "partial_opt" => true, "boxed" => true}.merge(offered.select { |k, _| k.includes?('.') }))
    offered["KindsSpecPt.moved"].should be_true
    d.should_not contain "KindsSpecPt.origin" # a constant, not a call
    d.should_not contain "Pt.x "              # a field is native, not a call
  end

  it "skips by name a statement the foreign side cannot write: without a block, with an optional argument, overloaded" do
    d = KindsSpec::Vocabulary.dump
    d.should match /\ncall element \d+ on_stash cb\(\) nil\n/
    d.should match /\nskip element \d+ note none nil a statement \(declared : Nil\) without a block: a statement is written for its block, its hook\n  arg text str req\n/
    d.should match /\nskip element \d+ on_tick cb\(\) nil a statement \(declared : Nil\) with an optional argument: its method takes its required arguments and its block\n/
    d.scan(/\nskip element \d+ on_mark cb\(\) nil a statement \(declared : Nil\) with overloads: one method per statement\n/).size.should eq 2
  end

  it "replays a builder with only its required arguments: every default is the signature's own" do
    kinds_app { |ui| ui.el("every", REQUIRED, action: ui.handler { }) }
    KindsSpec.log[0].should eq REQUIRED_SEEN
    KindsSpec.log[1].should eq({nil, 7, KindsSpec::Mode::B, CrymbleUI::Color.new(1, 2, 3), nil, KindsSpec::Edge::Left, 2.seconds,
                                1.0, -39, 9_u8, KindsSpec::Pt.origin}.inspect)
  end

  it "replays a builder with every argument set, a nilable given as nil and as a value, arrays empty and not" do
    all = REQUIRED.merge({"os" => "o", "oi" => 0, "oe" => KindsSpec::Mode::A.value, "oc" => nil, "oarr" => [] of Enc::V,
                          "ofl" => KindsSpec::Edge::None.value, "osp" => (-3).nanoseconds, "of" => Float64::INFINITY,
                          "dep" => 5, "ou" => 0_u8, "op" => [-1, "q", true] of Enc::V} of String => Enc::V)
    kinds_app { |ui| ui.el("every", all, action: ui.handler { }) }
    KindsSpec.log[0].should eq REQUIRED_SEEN
    KindsSpec.log[1].should eq({"o", 0, KindsSpec::Mode::A, nil, Array(Float64).new, KindsSpec::Edge::None, (-3).nanoseconds,
                                Float64::INFINITY, 5, 0_u8, KindsSpec::Pt.new(-1, "q", true)}.inspect)
    all2 = all.merge({"oc" => [1_u8, 1_u8, 1_u8, 1_u8] of Enc::V, "oarr" => [0.5, -0.0] of Enc::V, "os" => nil} of String => Enc::V)
    kinds_app { |ui| ui.el("every", all2, action: ui.handler { }) }
    KindsSpec.log[1].should eq({nil, 0, KindsSpec::Mode::A, CrymbleUI::Color.new(1_u8, 1_u8, 1_u8, 1_u8), [0.5, -0.0],
                                KindsSpec::Edge::None, (-3).nanoseconds, Float64::INFINITY, 5, 0_u8,
                                KindsSpec::Pt.new(-1, "q", true)}.inspect)
  end

  it "hands a typed block's payload to its slot, encoded by the block's types" do
    got = [] of {Int32, String}
    kinds_app { |ui| ui.handler { }; ui.el("every", REQUIRED, action: ui.handler { |r| got << {r.i32, r.str} }) }
    KindsSpec.block.not_nil!.call(-7, "ü")
    got.should eq [{-7, "ü"}]
  end

  it "replays children, an optional Proc given, an omitted optional, and rows of widgets the block builds" do
    fired = [] of {String, Int32}
    app, _ = kinds_app do |ui|
      ui.el("holder", {"id" => "h", "tag" => KindsSpec::Mode::C.value} of String => Enc::V) do
        ui.el("with_proc", {"label" => "p", "on_change" => ui.handler { |r| fired << {r.str, r.i32} }} of String => Enc::V)
        ui.el("omitting")
        cell = ->(label : String) { -> { ui.el("cell", {"label" => label} of String => Enc::V); nil } }
        ui.el("rows", value: [[cell.call("A"), cell.call("B")] of Enc::V, [cell.call("C"), cell.call("D")] of Enc::V] of Enc::V) { }
      end
    end
    KindsSpec.log.should eq [{:holder, "h", KindsSpec::Mode::C}.inspect, {:with_proc, "p", true}.inspect, {:omitting, 1, nil}.inspect]
    grid = app.find_all(&.is_a?(CrymbleUI::RecursiveGrid)).first
    grid.find_all(&.is_a?(CrymbleUI::Text)).map(&.as(CrymbleUI::Text).text).should eq ["A", "B", "C", "D"]
    KindsSpec.proc.not_nil!.call("v", KindsSpec::Mode::B)
    fired.should eq [{"v", 7}]
  end

  it "replays an optional Proc left unset as nil" do
    kinds_app { |ui| ui.el("with_proc", {"label" => "p"} of String => Enc::V) }
    KindsSpec.log.should eq [{:with_proc, "p", false}.inspect]
    KindsSpec.proc.should be_nil
  end

  it "answers a query and a struct's method through the call ops, by the dump's kinds" do
    calls = KindsSpec::Calls.new
    ui = Enc::Ui.new(KindsSpec.dump)
    echo = KindsSpec.dump.ops.find! { |o| o.name == "echo" }
    ui.write(echo, {"p" => [1, "e", true] of Enc::V, "modes" => [KindsSpec::Mode::A.value, KindsSpec::Mode::C.value] of Enc::V,
                    "sp" => 1.second} of String => Enc::V, nil, nil) { }
    r = CrymbleUIHost::Reader.new(calls.call(echo.op, ui.bytes))
    r.u8.should eq 1 # present
    r.u32.should eq 2
    {r.i32, r.str, r.u8}.should eq({4, "e", 0_u8})
    {r.i32, r.str, r.u8}.should eq({-1, "e", 0_u8})
    r.done?.should be_true
    ui = Enc::Ui.new(KindsSpec.dump)
    ui.write(echo, {"p" => [1, "e", true] of Enc::V, "modes" => [] of Enc::V} of String => Enc::V, nil, nil) { }
    calls.call(echo.op, ui.bytes).should eq Bytes[0]
    moved = KindsSpec.dump.ops.find! { |o| o.name == "KindsSpecPt.moved" }
    ui = Enc::Ui.new(KindsSpec.dump)
    ui.write(moved, {"self" => [1, "m", false] of Enc::V} of String => Enc::V, nil, nil) { }
    r = CrymbleUIHost::Reader.new(calls.call(moved.op, ui.bytes))
    {r.i32, r.str, r.u8}.should eq({2, "m", 0_u8})
  end
end

# THE WIRE CONSTRUCTOR (docs/dump_format.md): one rule with a tie-break, over the spec's structs (support/kinds.cr)
private def call_ask(name : String, args : Hash(String, Enc::V)) : Bytes
  o = KindsSpec.dump.ops.find! { |x| x.name == name }
  ui = Enc::Ui.new(KindsSpec.dump)
  ui.write(o, args, nil, nil) { }
  KindsSpec::Calls.new.call(o.op, ui.bytes).dup
end

private def answer(name : String, args : Hash(String, Enc::V)) : Enc::V
  o = KindsSpec.dump.ops.find! { |x| x.name == name }
  r = CrymbleUIHost::Reader.new(call_ask(name, args))
  v = Enc.get(o.ret, r, KindsSpec.dump)
  r.done?.should be_true
  v
end

describe "the wire constructor" do
  d = KindsSpec::Vocabulary.dump

  it "takes fields of every wired type: bytes, a struct (derived first), an enum, each also nilable" do
    d.should contain "\nstruct KindsSpecBlob key:str bytes:opt:bytes=nil\n"
    d.should contain "\nstruct KindsSpecOuter inner:struct:KindsSpecInner mode:enum:KindsSpecMode tint:opt:struct:Color=nil\n"
    d.index!("struct KindsSpecInner n:i32\n").should be < d.index!("struct KindsSpecOuter ")
    o = answer("outer_of", {"o" => [[4] of Enc::V, KindsSpec::Mode::C.value, [1_u8, 2_u8, 3_u8, 4_u8] of Enc::V] of Enc::V} of String => Enc::V)
    o.should eq [[5] of Enc::V, KindsSpec::Mode::C.value, [1_u8, 2_u8, 3_u8, 4_u8] of Enc::V] of Enc::V
    o = answer("outer_of", {"o" => [[0] of Enc::V, KindsSpec::Mode::A.value, nil] of Enc::V} of String => Enc::V)
    o.should eq [[1] of Enc::V, KindsSpec::Mode::A.value, nil] of Enc::V
  end

  it "breaks a tie by the constructor of scalar fields alone, and gives no kind when two remain or none" do
    d.should contain "\nstruct KindsSpecTied a:i32 b:i32\n"
    answer("tied", {"t" => [2, 3] of Enc::V} of String => Enc::V).should eq 5
    d.should contain "\nskip query #{KindsSpec.dump.ops.find! { |o| o.name == "twice" }.op} twice none i32 t: KindsSpec::Twice has no wire kind (2 wire constructors: b, a; a)\n"
    d.should contain " shadow none i32 s: KindsSpec::Shadow has no wire kind (no public initialize of fields that are its getters)\n"
    d.should_not contain "struct KindsSpecTwice"
    d.should_not contain "struct KindsSpecShadow"
  end

  it "builds a struct by name: an omitted parameter keeps its default" do
    d.should contain "\nstruct KindsSpecPartial n:i32 last:i32=9\n"
    answer("partial", {"n" => 7} of String => Enc::V).should eq [7, 9] of Enc::V
    # the replay's own reader: `n` and `last` by name, `more` its default (one entry)
    p = CrymbleUIHost::Wire.read(CrymbleUIHost::Reader.new(Bytes[7, 0, 0, 0, 5, 0, 0, 0]), KindsSpec::Partial)
    {p.n, p.extra, p.last}.should eq({7, 1, 5})
  end

  it "writes a default as a literal only: a struct's, an enum's or bytes' is not written, nor a constant of such fields" do
    d.should contain "\nstruct KindsSpecDefaults n:i32 inner:struct:Color mode:enum:KindsSpecMode raw:bytes tint:opt:struct:Color=nil scale:f64=1.5\n"
    d.should_not contain "const unit"
    # what the foreign side's literal reader takes (a number, a bool, nil) is written; a string is not, nor a constant
    # with a string or a nilable field
    d.should match /\nstruct KindsSpecWorded n:i32=2 label:str\n(?!  const)/
    d.should match /\nstruct KindsSpecMaybe n:i32 m:opt:i32=nil\n(?!  const)/
    # the fields without a written default are arguments: what crosses is what was given
    v = [5, [1_u8, 2_u8, 3_u8, 4_u8] of Enc::V, KindsSpec::Mode::C.value, Bytes[7, 8], nil, 2.5] of Enc::V
    answer("defaults_of", {"d" => v} of String => Enc::V).should eq v
  end

  it "gives the structs of a cycle no kind, each naming the cycle from itself, and derives on" do
    skip = ->(q : String, arg : String, why : String) { /\nskip query \d+ #{q} none i32 #{arg}: #{Regex.escape(why)}\n/ }
    d.should match skip.call("cycle_a", "c", "KindsSpec::CycleA has no wire kind (its fields lead back to it: " \
                                             "KindsSpec::CycleA -> KindsSpec::CycleB -> KindsSpec::CycleA)")
    d.should match skip.call("cycle_b", "c", "KindsSpec::CycleB has no wire kind (its fields lead back to it: " \
                                             "KindsSpec::CycleB -> KindsSpec::CycleA -> KindsSpec::CycleB)")
    # three: each member names all three (the reason of the one asked for, and of the others in their omit lines)
    d.should match skip.call("ring", "r", "KindsSpec::Ring1 has no wire kind (its fields lead back to it: " \
                                          "KindsSpec::Ring1 -> KindsSpec::Ring2 -> KindsSpec::Ring3 -> KindsSpec::Ring1)")
    d.should match skip.call("selfish", "s", "KindsSpec::Selfish has no wire kind (its field s is of its own type: a cycle)")
    # a struct that only names a member: its field has no kind, and why
    d.should match skip.call("referrer", "r", "KindsSpec::Referrer has no wire kind (its field c has no kind: KindsSpec::CycleA " \
                                              "has no wire kind (its fields lead back to it: KindsSpec::CycleA -> KindsSpec::CycleB -> KindsSpec::CycleA))")
    d.should_not contain "struct KindsSpecCycle"
    d.should_not contain "struct KindsSpecRing"
  end

  it "lets a struct with an omitted parameter cross toward the foreign side only: no def, block or property takes one" do
    why = "KindsSpecPartial crosses toward the foreign side only (its constructor's more has no getter)"
    d.should match /\nskip query \d+ partial_n none i32 p: #{Regex.escape(why)}\n  omit p KindsSpec::Partial req #{Regex.escape(why)}\n/
    d.should match /\ncall query \d+ partials none i32\n  arg n i32 opt 0\n  omit p \(Array\(KindsSpec::Partial\)\|Nil\) opt #{Regex.escape(why)}\n/
    d.should match /\nskip method \d+ KindsSpecPartial.doubled none i32 self: #{Regex.escape(why)}\n  arg self struct:KindsSpecPartial req\n/
    d.should match /\nskip element \d+ partial_block ! Text its block returns #{Regex.escape(why)}\n/
    d.should contain "\n  skip part= #{why}\n"
    # a struct holding one crosses one way too; both are answered
    d.should contain "\nstruct KindsSpecHolder part:struct:KindsSpecPartial\n"
    d.should match /\nskip query \d+ holder_n none i32 h: KindsSpecHolder crosses toward the foreign side only \(its field part is a KindsSpecPartial\)\n/
    answer("holder_of", {"n" => 3} of String => Enc::V).should eq [[3, 9] of Enc::V] of Enc::V
  end

  it "skips a builder whose required argument crosses toward the foreign side only, naming why; omits an optional one" do
    why = "KindsSpecPartial crosses toward the foreign side only (its constructor's more has no getter)"
    d.should match /\nskip element \d+ partial_frame children VStack p: #{Regex.escape(why)}\n  omit p KindsSpec::Partial req #{Regex.escape(why)}\n/
    d.should match /\ncall element \d+ partial_opt none Text\n  arg n i32 opt 0\n  omit p \(KindsSpec::Partial\|Nil\) opt #{Regex.escape(why)}\n/
  end

  it "reads a block that answers a widget as one element (`ret:el`), and refuses to compose it: one element is no children" do
    d.should match /\ncall element \d+ boxed ret:el VStack\n  arg id opt:str opt nil\n/
    # its body has the composable shape, but a composite's block is its children, which a `ret:el` block is not
    KindsSpec::Composites::NOT_COMPOSABLE.to_h["boxed"].should eq "its block answers a widget (`ret:el`: the one element it makes), not children"
    KindsSpec::Composites::NOT_COMPOSABLE.to_h["holder"].should start_with "is 2 expressions"
  end

  it "derives crymbleui's ThemeData: its name, colours and constants, toward the foreign side only (its all_colors)" do
    line = d.lines.find! { |l| l.starts_with?("struct ThemeData ") }
    fields = line.split(' ')[2..]
    colors = CrymbleUI::ThemeData::COLOR_FIELDS.size
    fields.size.should eq 1 + colors + CrymbleUI::ThemeData::CONSTANT_FIELDS.size # 58 today
    fields.first(2).should eq ["name:str", "app_background:struct:Color"]
    fields.last.should eq "brightness_cursor_delta:i32"
    fields.count(&.ends_with?(":struct:Color")).should eq colors
    d.should match /\nskip query \d+ theme_named none str t: ThemeData crosses toward the foreign side only \(its constructor's all_colors has no getter\)\n/
    d.should match /\ncall query \d+ theme_of none struct:ThemeData\n/
    d.should match /\ncall method \d+ ThemeData.from_json_string none struct:ThemeData\n  arg json_str str req\n/
    %w([] []? merge_colors!).each { |n| d.should match /\nskip method \d+ ThemeData.#{Regex.escape(n)} / }
    t = answer("theme_of", {"dark" => false} of String => Enc::V).as(Array(Enc::V))
    t.size.should eq fields.size
    t[0].should eq CrymbleUI::Theme.current.name
  end
end

describe "the bytes kind" do
  it "crosses both ways: empty, large, with zeros inside, in a struct and answered" do
    [Bytes.empty, Bytes[0, 0, 7, 0], Bytes.new(1 << 20) { |i| (i % 251).to_u8 }].each do |b|
      r = CrymbleUIHost::Reader.new(call_ask("reversed", {"b" => b} of String => Enc::V))
      r.bytes.should eq b.dup.reverse!
      r.done?.should be_true
    end
    answer("blob_size", {"b" => ["k", Bytes[0, 0, 0]] of Enc::V} of String => Enc::V).should eq 3
    answer("blob_size", {"b" => ["k", nil] of Enc::V} of String => Enc::V).should eq -1
    answer("blob_of", {"key" => "k", "n" => 3} of String => Enc::V).should eq ["k", Bytes[0, 1, 2]] of Enc::V
    answer("blob_of", {"key" => "k", "n" => -1} of String => Enc::V).should eq ["k", nil] of Enc::V
  end

  it "refuses a length that lies, naming it, before anything runs" do
    o = KindsSpec.dump.ops.find! { |x| x.name == "blob_size" }
    # key "k", bytes present, a length of 9 with 2 bytes left
    lie = Bytes[1, 0, 0, 0, 107, 1, 9, 0, 0, 0, 1, 2, 0xFF]
    expect_raises(CrymbleUIHost::Refusal, /truncated: 9 bytes of data, 3 left \(at byte 10 of 13\)/) do
      KindsSpec::Calls.new.call(o.op, lie)
    end
    expect_raises(CrymbleUIHost::Refusal, /truncated: 4294967295 bytes of data, 1 left/) do
      KindsSpec::Calls.new.call(KindsSpec.dump.ops.find! { |x| x.name == "reversed" }.op, Bytes[0xFF, 0xFF, 0xFF, 0xFF, 0xFF])
    end
  end
end
