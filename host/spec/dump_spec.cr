require "./spec_helper"

# The dump of crymbleui's vocabulary, as the Rust generator reads it (docs/dump_format.md)
describe CrymbleUIHost::Vocabulary do
  it "parses whole: every line is one the format defines" do
    d = Enc::Dump.new(CrymbleUIHost::Vocabulary.dump)
    d.ops.count(&.set.== "element").should be > 40
    d.structs.keys.should contain "Color"
  end

  it "derives what a hand list once said: combo_box's items, recursive_grid's rows, no deny list" do
    d = CrymbleUIHost::Vocabulary.dump
    d.should contain "\n  arg items arr:str opt [] of String\n"
    d.should match /\ncall element \d+ recursive_grid ret:arr:arr:el RecursiveGrid\n/
    d.should match /\ncall element \d+ drop_zone children DropZoneBox\n  arg accept_types arr:str req\n/
    d.should match /\nskip element \d+ widget none Widget w: a Widget instance: the foreign side holds none\n  omit w Widget req a Widget instance: the foreign side holds none\n/
    d.should match /\ncall command \d+ after cb\(\) nil\n  arg delay span req\n/
    d.should match /\ncall query \d+ measure_text none struct:Size\n  arg text str req\n  arg font_scale i32 req\n/
    d.should contain "\nstruct Rect x:f64 y:f64 width:f64 height:f64\n"
    d.should contain "\nstruct Color r:u8 g:u8 b:u8 a:u8=255\n  const white 255 255 255 255\n"
    d.should contain "\n  arg color opt:struct:Color~ThemeColorRef opt nil\n"
    d.should_not contain "DENIED"
  end

  it "lists exactly the value structs crymbleui's signatures name, each by its wire constructor (ImageSource's bytes)" do
    d = CrymbleUIHost::Vocabulary.dump
    d.lines.select(&.starts_with?("struct ")).should eq [
      "struct Color r:u8 g:u8 b:u8 a:u8=255",
      "struct ImageSource key:str bytes:opt:bytes=nil",
      "struct Rect x:f64 y:f64 width:f64 height:f64",
      "struct Vec2 x:f64 y:f64",
      "struct Size width:f64 height:f64",
      CrymbleUIHost::Vocabulary.dump.lines.find!(&.starts_with?("struct ThemeData ")), # its fields: themes_spec
      "struct BoxConstraints min_width:f64=0.0 max_width:f64=Infinity min_height:f64=0.0 max_height:f64=Infinity",
      "struct Percent value:f64",
    ]
    # both `image` overloads offered: a path, and a source (crymbleui's `embed_image`)
    d.should match /\ncall element \d+ image none Image\n  arg path str req\n/
    d.should match /\ncall element \d+ image none Image\n  arg source struct:ImageSource req\n/
  end

  it "hashes the dump with FNV-1a 64" do
    CrymbleUIHost.hash_of("").should eq 0xcbf29ce484222325_u64
    CrymbleUIHost.hash_of("a").should eq 0xaf63dc4c8601ec8c_u64
    CrymbleUIHost::Vocabulary.hash.should eq CrymbleUIHost.hash_of(CrymbleUIHost::Vocabulary.dump)
  end

  it "skips a builder only for a reason its signature gives, and offers every builder tutorials 1-10 and the todo app use" do
    d = Enc::Dump.new(CrymbleUIHost::Vocabulary.dump)
    %w(window vstack hstack text button checkbox text_input scroll_view combo_box expanded spacer tabs tab tree_node
      menubar menu menu_item separator statusbar cpu_monitor window_panel layer aligned_layer popup flow flexible).each do |n|
      d.op("element", n).should_not be_empty
    end
  end
end
