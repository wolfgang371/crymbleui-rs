require "./host"

lib LibCrymbleUI
  # Checked by the foreign side before it calls any table function: the table's size, and the FNV-1a 64 of the dump
  # this library derives (host/docs/dump_format.md, "The handshake"); its wire revision, which the foreign side names
  # beside the hashes when they differ, sits where the header had its padding (an older library leaves it 0)
  struct Header
    table_size : UInt32
    wire : UInt32
    vocabulary : UInt64
  end

  # The boundary, version 1: seven functions, each a C function pointer
  struct Table
    header : Header
    start : Void*      # (callbacks*) -> handle > 0
    run : Void*        # (callbacks*) -> 0 closed, 1 a callback failed
    drop : Void*       # (handle) -> 0
    act : Void*        # (handle, act, target*, tlen, arg*, alen) -> 0 done, 1 a callback failed
    query : Void*      # (handle, query, target*, tlen, out**, n*) -> 0, or the answer (present, checked)
    call : Void*       # (op, args*, alen, out**, out_len*) -> 0
    last_error : Void* # (out**, out_len*) -> 0
  end
end

# THE TABLE the static library hands the foreign entry (host/docs/dump_format.md, "The boundary"). Everything runs on
# crymbleui's GUI thread. Every function rescues: no exception leaves it; -1 and `last_error` instead. Arguments are
# borrowed for the call; an out-buffer lives until the next table call. From inside a callback only `call` and
# `last_error` are allowed (the others answer -1).
module CrymbleUIHost::ABI
  @@error = ""
  # the last out-buffer, kept alive until the next table call
  @@out = Bytes.empty
  @@calls = Calls.new
  @@table : LibCrymbleUI::Table = ABI.make_table

  # The table: its address stays the same for the process
  def self.table : LibCrymbleUI::Table*
    pointerof(@@table)
  end

  protected def self.make_table : LibCrymbleUI::Table
    t = LibCrymbleUI::Table.new
    t.header = LibCrymbleUI::Header.new(table_size: sizeof(LibCrymbleUI::Table).to_u32, wire: WIRE_REVISION.to_u32, vocabulary: Vocabulary.hash)
    t.start = ->(cb : LibCrymbleUI::Callbacks*) { ABI.start(cb) }.pointer
    t.run = ->(cb : LibCrymbleUI::Callbacks*) { ABI.run(cb) }.pointer
    t.drop = ->(h : Int32) { ABI.drop(h) }.pointer
    t.act = ->(h : Int32, act : UInt32, tp : UInt8*, tn : LibC::SizeT, ap : UInt8*, an : LibC::SizeT) { ABI.act(h, act, tp, tn, ap, an) }.pointer
    t.query = ->(h : Int32, q : UInt32, tp : UInt8*, tn : LibC::SizeT, o : UInt8**, n : LibC::SizeT*) { ABI.query(h, q, tp, tn, o, n) }.pointer
    t.call = ->(op : UInt32, ap : UInt8*, an : LibC::SizeT, o : UInt8**, n : LibC::SizeT*) { ABI.call(op, ap, an, o, n) }.pointer
    t.last_error = ->(o : UInt8**, n : LibC::SizeT*) { ABI.last_error(o, n) }.pointer
    t
  end

  # A table function's body: a raise becomes -1 and its message the last error
  private def self.guard(what : String, outside_callbacks = true, & : -> Int32) : Int32
    raise Refusal.new("#{what}: not from a callback") if outside_callbacks && Host.in_callback?
    yield
  rescue ex
    @@error = ex.message || ex.class.name
    -1
  end

  private def self.bytes(p : UInt8*, n : LibC::SizeT) : Bytes
    n == 0 ? Bytes.empty : Bytes.new(p, n, read_only: true)
  end

  private def self.out(b : Bytes, p : UInt8**, n : LibC::SizeT*) : Int32
    @@out = b
    p.value = b.to_unsafe
    n.value = LibC::SizeT.new(b.size)
    0
  end

  def self.start(cb : LibCrymbleUI::Callbacks*) : Int32
    guard("start") { Headless.start(cb.value).handle }
  end

  def self.run(cb : LibCrymbleUI::Callbacks*) : Int32
    guard("run") { Windowed.run(cb.value) }
  end

  def self.drop(h : Int32) : Int32
    # from a callback: refused, and the app ends when the act it runs in returns (the foreign side keeps what the
    # app's callbacks use, as it cannot know when that is)
    Headless.live.try { |a| a.ending = true if a.handle == h } if Host.in_callback?
    guard("drop") { Headless.of(h).finish; 0 }
  end

  def self.act(h : Int32, act : UInt32, t : UInt8*, tn : LibC::SizeT, a : UInt8*, an : LibC::SizeT) : Int32
    guard("act") do
      app = Headless.of(h)
      rc = app.act(act, Session.text(bytes(t, tn)), bytes(a, an))
      @@error = app.host.failure.to_s if rc == 1 # the failure, for a foreign side that kept none (a refused build)
      rc
    end
  end

  # 1 text, 2 present, 3 checked, 4 scroll_y (target: an id); 5 pixels, 6 the text log since the last ask, 7 counters,
  # 8 the GC's live bytes after a full collection, 9 the widget tree (Session#tree), 10 the image log since the last ask
  def self.query(h : Int32, q : UInt32, t : UInt8*, tn : LibC::SizeT, o : UInt8**, n : LibC::SizeT*) : Int32
    guard("query") do
      app = Headless.of(h)
      d = app.session.driver
      id = Session.text(bytes(t, tn))
      case q
      when 1 then out(d.text(id).to_slice, o, n)
      when 2 then out(Bytes.empty, o, n); d.present?(id) ? 1 : 0
      when 3 then out(Bytes.empty, o, n); d.checked?(id) ? 1 : 0
      when 4
        view = d.find(id).as?(CrymbleUI::ScrollView) || raise Refusal.new("\"#{id}\" is no ScrollView: it has no scroll_y")
        out(Session.f64_bytes(view.scroll_offset.y), o, n)
      when  5 then out(app.session.pixels, o, n)
      when  6 then out(Session.encode_log(app.session.text_log), o, n)
      when  7 then out(app.counters_record, o, n)
      when  8 then out(Headless.gc_live_record, o, n)
      when  9 then out(app.session.tree.to_slice, o, n)
      when 10 then out(Session.encode_images(app.session.image_log), o, n)
      else         raise Refusal.new("no query #{q} (1 text, 2 present, 3 checked, 4 scroll_y, 5 pixels, 6 text log, 7 counters, 8 GC live, 9 tree, 10 image log)")
      end
    end
  end

  # The dump's query, command and method lines: a command acts on the app whose callback runs
  def self.call(op : UInt32, a : UInt8*, an : LibC::SizeT, o : UInt8**, n : LibC::SizeT*) : Int32
    guard("call", outside_callbacks: false) do
      calls = Host.current.try(&.calls) || @@calls
      out(calls.call(op, bytes(a, an)), o, n)
    end
  end

  def self.last_error(o : UInt8**, n : LibC::SizeT*) : Int32
    o.value = @@error.to_unsafe
    n.value = LibC::SizeT.new(@@error.bytesize)
    0
  end
end
