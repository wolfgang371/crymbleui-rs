require "./spec_helper"

# THEMES AND THE BACKGROUND (host/docs/dump_format.md, "Globals", "The background"): crymbleui's process-wide theme
# as a foreign app reads and switches it - `Theme.current` and `Theme.set`, class defs of the host's query owner
# `Global::Theme` - a theme named by `ThemeName`, the registry's names read when the dump is made; `ThemeData` derived
# from crymbleui's own struct; the version of the crymbleui linked; and `app_background_color`, asked of the foreign
# side every frame as crymbleui asks an app, at the `answer` callback's reserved slot (none answered: asked no more).
private def op(set : String, name : String) : Int32
  Enc.dump.op(set, name).first.op
end

# a call's arguments: the one required i32, then the end of the setters
private def i32_bytes(v : Int32) : Bytes
  w = CrymbleUIHost::Writer.new
  w.i32(v)
  w.u8(0xFF_u8)
  w.to_slice.dup
end

private def color_answer(c : CrymbleUI::Color?) : Bytes
  w = CrymbleUIHost::Writer.new
  CrymbleUIHost::Wire.write(w, c, CrymbleUI::Color?)
  w.to_slice.dup
end

# A foreign side whose build is a window with one button; its background is what `answer_with` answers (nil: none,
# the foreign app does not answer it), each ask counted
private class Backdrop < CrymbleUIHost::Foreign
  property answer_with : Bytes? = nil
  # a theme its build switches to, through `Theme.set`'s call (nil: none)
  property set_in_build : Int32? = nil
  getter asked = 0
  getter builds = 0
  @ui = Enc::Ui.new

  def build_bytes : Bytes
    @builds += 1
    set_in_build.try { |v| CrymbleUIHost::Calls.new.call(op("query", "Theme.set"), i32_bytes(v)) }
    @ui = Enc::Ui.new
    @ui.el("window", {"title" => "bg", "width" => 200, "height" => 100}) do
      @ui.el("button", {"label" => "b"}, action: @ui.handler { })
    end
    @ui.bytes
  end

  def event(slot : UInt32, payload : Bytes) : Bool
    @ui.handlers[slot].call(CrymbleUIHost::Reader.new(payload))
    false
  end

  def background : Bytes
    @asked += 1
    @answer_with || Bytes.empty
  end
end

private def corner(s : CrymbleUIHost::Session) : Array(UInt8)
  s.pixels[0, 4].to_a
end

describe "themes" do
  it "lists the version of the crymbleui linked, after the wire's revision and the callbacks" do
    Enc.dump # the dump parses
    lines = CrymbleUIHost::Vocabulary.dump.lines
    lines[1..3].map(&.split(' ').first).should eq %w[wire callbacks version] # the header's order (dump_format.md)
    lines[3].should eq "version #{CrymbleUI::VERSION}"
  end

  it "lists the theme names of crymbleui's registry, in its order, as the enum ThemeName" do
    names = CrymbleUI::Theme.available
    names.should eq [:light, :dark] # what the registry holds today: the line follows it
    CrymbleUIHost::Vocabulary.dump.should contain "\nenum ThemeName #{names.map_with_index { |n, i| "#{n}=#{i}" }.join(' ')}\n"
  end

  it "derives ThemeData from crymbleui's own struct: its name, then every colour and constant it lists, in order" do
    line = CrymbleUIHost::Vocabulary.dump.lines.find! { |l| l.starts_with?("struct ThemeData ") }
    want = ["name:str"]
    CrymbleUI::ThemeData::COLOR_FIELDS.each_key { |k| want << "#{k}:struct:Color" }
    CrymbleUI::ThemeData::CONSTANT_FIELDS.each { |k, v| want << "#{k}:#{v[1] == Float64 ? "f64" : "i32"}" }
    line.split(' ')[2..].should eq want
    want.size.should eq 58
  end

  it "marks ThemeData as crossing toward the foreign side only, with why, and no other struct" do
    lines = CrymbleUIHost::Vocabulary.dump.lines
    marked = lines.each_index.select { |i| lines[i].starts_with?("  oneway ") }.map { |i| {lines[i - 1].split(' ')[0, 2], lines[i]} }.to_a
    marked.should eq [{["struct", "ThemeData"], "  oneway its constructor's all_colors has no getter"}]
  end

  it "offers Theme.current and Theme.set as class defs of the query owner Global::Theme" do
    d = CrymbleUIHost::Vocabulary.dump
    d.should match /\ncall query \d+ Theme\.current none struct:ThemeData\n/
    d.should match /\ncall query \d+ Theme\.set none nil\n  arg name enum:ThemeName req\n/
    d.lines.reject(&.starts_with?('#')).join('\n').should_not contain "Global" # the comment line names the owner
  end

  it "Theme.set switches crymbleui's theme; Theme.current answers it, field by field; outside every callback too" do
    calls = CrymbleUIHost::Calls.new # no app, no callback: Crystal's Theme.set and Theme.current need none
    dark = CrymbleUI::Theme.available.index!(:dark)
    calls.call(op("query", "Theme.set"), i32_bytes(dark)).should eq Bytes.empty
    CrymbleUI::Theme.current_name.should eq :dark
    # read as the foreign side reads it: by the dump's struct line
    r = CrymbleUIHost::Reader.new(calls.call(op("query", "Theme.current"), Bytes[0xFF]).dup)
    got = Enc.get("struct:ThemeData", r)
    r.done?.should be_true
    t = CrymbleUI::Theme.current
    want = [t.name] of Enc::V
    {% for f, _k in CrymbleUI::ThemeData::COLOR_FIELDS %}
      want << [t.{{f.id}}.r, t.{{f.id}}.g, t.{{f.id}}.b, t.{{f.id}}.a] of Enc::V
    {% end %}
    {% for f, _k in CrymbleUI::ThemeData::CONSTANT_FIELDS %}
      want << t.{{f.id}}
    {% end %}
    got.should eq want
    want[0].should eq "Dark"
    calls.call(op("query", "Theme.set"), i32_bytes(CrymbleUI::Theme.available.index!(:light)))
    CrymbleUI::Theme.current_name.should eq :light
  end

  it "refuses Theme.set inside a build by name, and switches nothing: a build is replayed after it returns" do
    side = Backdrop.new
    side.set_in_build = CrymbleUI::Theme.available.index!(:dark)
    ex = expect_raises(CrymbleUIHost::Refusal) { CrymbleUIHost::Session.new(CrymbleUIHost::GenApp.new(side)) }
    ex.message.to_s.should start_with "Theme.set belongs in a callback or in start, not in build: "
    CrymbleUI::Theme.current_name.should eq :light
    side.builds.should eq 1
  end

  it "refuses a theme name past the registry's, and switches nothing" do
    calls = CrymbleUIHost::Calls.new
    [2, -1].each do |v|
      ex = expect_raises(CrymbleUIHost::Refusal) { calls.call(op("query", "Theme.set"), i32_bytes(v)) }
      ex.message.to_s.should contain "#{v} is no ThemeName (light=0, dark=1)"
    end
    CrymbleUI::Theme.current_name.should eq :light
  end

  it "starts every headless app in the light theme, whatever the app before left" do
    CrymbleUI::Theme.set(:dark)
    s = CrymbleUIHost::Session.new(CrymbleUIHost::GenApp.new(Backdrop.new))
    CrymbleUI::Theme.current_name.should eq :light
    s.close
  end

  it "asks the background every frame, and shows the answer; a change without a rebuild shows at the next frame" do
    side = Backdrop.new
    side.answer_with = color_answer(CrymbleUI::Color.new(0, 40, 0))
    app = CrymbleUIHost::GenApp.new(side)
    s = CrymbleUIHost::Session.new(app)
    corner(s).should eq [0, 40, 0, 255]
    asked = side.asked
    asked.should be >= 1
    side.answer_with = color_answer(CrymbleUI::Color.new(0, 0, 40))
    s.act(1, "b", Bytes.empty) # an action that rebuilds nothing
    corner(s).should eq [0, 0, 40, 255]
    side.builds.should eq 2 # the session's start built twice; nothing since
    side.asked.should be > asked
    side.answer_with = color_answer(nil) # crymbleui's own: white headless
    s.act(1, "b", Bytes.empty)
    corner(s).should eq [255, 255, 255, 255]
    s.close
  end

  it "asks a foreign side that does not answer the background once, never again" do
    side = Backdrop.new
    s = CrymbleUIHost::Session.new(CrymbleUIHost::GenApp.new(side))
    3.times { s.act(1, "b", Bytes.empty); s.act(6, "", Bytes.empty) }
    side.asked.should eq 1
    corner(s).should eq [255, 255, 255, 255]
    s.close
  end

  it "refuses a background answer that does not decode, naming it" do
    side = Backdrop.new
    app = CrymbleUIHost::GenApp.new(side)
    side.answer_with = Bytes[1, 2] # a colour cut short
    ex = expect_raises(CrymbleUIHost::Refusal) { app.app_background_color }
    ex.message.to_s.should contain "the answer of app_background_color"
    side.answer_with = Bytes[0, 7] # nil, then a byte more
    ex = expect_raises(CrymbleUIHost::Refusal) { app.app_background_color }
    ex.message.to_s.should contain "1 bytes follow it"
  end
end
