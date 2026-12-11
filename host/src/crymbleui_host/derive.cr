require "./wire"
require "./owners"
require "./foreign_widget" # its paint replay is derived here (PaintReplay)
require "./composites"     # the twins of the composable builders (Composites)
require "./matrix"         # GridLens, the matrix builder's parameter

# THE VOCABULARY, derived by macro from its owners' signatures: nothing in it is listed by hand.
# `derive` (called unqualified: the owners' restrictions resolve where it expands) reads every public def of the
# owners of each set -
#
#   element   builders, each returning the widget it places   (DSL::BuilderMethods, Host::Builders)
#   compose   the twins of the composable builders, numbered    (Host::Composites, composites.cr)
#             among the elements: each places a widget too
#   paint     emitters, each declared `: Nil`                  (PrimitiveBuilder)
#   query     answers to a callback, each returning a value     (Host::Queries), and crymbleui's process-wide
#             state read and set from anywhere: the CLASS defs  (Host::Global::Theme: `Theme.current`, `Theme.set`)
#             of an owner, named `<its own name>.<def>`
#   command   what an action asks of the app                   (Host::Commands)
#   method    the defs of every value struct the above name     (Rect#intersection, BoxConstraints.tight, ...),
#             and of a Timer they answer                        (Timer#cancel)
#
# plus, for their TYPES only, the defs the foreign side answers (Foreign: a custom widget's measure takes
# BoxConstraints and answers a Size, its paint takes a Rect): the value structs they name are listed with their
# methods, and the defs themselves write no line -
#
# - and gives each parameter its wire kind from its type restriction alone. A def whose required parameter, block or
# return has no kind is a `skip` with its parameters and the reason; an optional parameter without one is an `omit`
# (the call is offered without it, crymbleui's default applies). Out of the same reading come the dump
# (`Vocabulary.text`, format: docs/dump_format.md), the check of an encoded stream and its replay into the real
# defs (replay.cr): op numbers, slots and kinds cannot disagree between them.
module CrymbleUIHost
  # An optional argument the stream did not set: its default applies
  struct Unset
  end

  # How deep blocks may nest in one stream: the check recurses once a level, and a malformed stream must not
  # overflow its stack (a fiber's 8 MB holds far more than this; no UI nests a thousand containers)
  MAX_DEPTH = 1000

  # THE WIRE'S REVISION (docs/dump_format.md, "The wire's revision"): what the dump's lines do not say - the bytes of a
  # kind, the streams' framing, the callbacks and their answers - as this host reads and writes them. Raised with
  # every change of them; the dump carries it (`wire <n>`), so the vocabulary hash both halves compare at start covers
  # it (the one place the number is kept; rust/crymbleui/wire.samples records each kind's bytes under it, compared by
  # both halves' tests). 1: custom widgets; 2: a custom widget's label; 3: matrices (the grid kind and callback, a
  # cell's action slots, the fourteenth counter); 4: a cell's action carries the number of actions its cell made; 5: a
  # cell's answer carries the id of its actions, its action names that id, cells that left are told, a fifteenth counter
  # - and, made apart from it, a second 5: the set and drag kinds; 6: the two 5s in one; 7: the tree's first line says
  # the window's size now and whether the app is in a real window; 8: handles (the class and prop lines, the handle
  # slot, a build's writes after its root, the handle calls) - and, made apart from it, a second 8: the timer kind (a
  # repeating command's answer and its methods' receiver); 9: the two 8s in one; 10: the live-tree read (the handle
  # calls root and find_all, find_all's answer) - and, made apart from it, a second 10: the bytes kind, and value
  # structs of fields beyond scalars (bytes, enums, structs, nilables) built by name; 11: the two 10s in one; 12: the
  # function kind and the answer callback, statements and the hook space their blocks live in (the event of the hooks
  # that left) - and, made apart from it, a second 12: composites (the compose set, the decoration kind, a decoration's
  # foreground painted by the kind after its background's); 13: the two 12s in one; 14: the `kinds` callback (the
  # foreign side's registry bounds the kinds), statements after the build's root, its writes behind WRITES, the dump's
  # `callbacks` line - and, made apart from it, a second 14: a drag of a widget instance (the drag kind's tag 2, by
  # handle; the handle call `is`), the `ret:el` block (an unplaced element) - and a third 14:
  # the version line, a query owner's class defs (`Theme.set`), the theme registry's names (`enum ThemeName`), the
  # background at the answer callback's reserved slot; 15: the three 14s in one; 16: hover - the `userdata` kind (an
  # element's user data, which closes it with the handle slot and never crosses), the handle call `hovered_widget` -
  # and, made apart from it, a second line of revisions: 16, a matrix's spans (merged cells) at the answer callback's
  # second reserved slot, the `span` lines, the seventeenth counter; 17: taken by the first line; 18: the matrix adapter
  # derived whole (the `grid` and adapter `const` lines in place of the `span` lines), its answers at the answer
  # callback's third reserved slot, the handle call `announce`, the eighteenth counter; 19: taken by the first line; 20:
  # a default named by its grid's type - an adapter answer handed on to another grid's default (u8 2), a span tile of
  # none only from a type that does not write the def, overlapping spans answered as given; the per-frame defs answers
  # (kinds `u8`, `nil`), a lens the foreign side's name of it and a matrix a build left out asked with its own until the
  # next build; 21: the two lines in one (the handle call `announce` after `hovered_widget`: 0x8000_0007), and
  # the event callback's third answer, 2: the event ran none of the app's code (a worker's mailbox tick that found
  # nothing queued; a matrix's span memo is kept) - and, made on the first line apart from 21, its 19: bindings - the
  # `bind:` kind (a binding's place in its build), the build's values behind u16 0xFFFE, the event slots of bound
  # writes (0x6000_0000 | place); 22: the two in one (a bound write's event is one that ran the app's code: it drops a
  # matrix's span memo); 23: the tree's first line says ` not resizable` when the build's window asked for that. The
  # callbacks' shape needs no reviewer: the dump names the fields of
  # `LibCrymbleUI::Callbacks`, read from the struct itself, so a callback added changes the hash without this number
  # (the crate's struct must follow, or it does not compile); this number is for what no line says - a callback's
  # meaning, the framing
  WIRE_REVISION = 23

  # The setter slot that enters an element into its build's handle table (host/docs/dump_format.md, "Handles")
  HANDLE = 0xFD_u8

  # The streams' markers (host/docs/dump_format.md, "The streams"): an element's setters end at END_ARGS, a block's
  # children at END_CHILDREN, a build's bindings' values begin with BINDS and its writes through its handles with
  # WRITES (both after its root and the statements after it). The u16 stand where an op would: `derive` refuses an
  # element or emitter op that reaches them
  END_ARGS     = 0xFF_u8
  END_CHILDREN = 0xFFFF_u16
  WRITES       = 0xFFFF_u16
  # the values of the build's bindings begin (after its root and the statements after it, before WRITES)
  BINDS = 0xFFFE_u16

  # Whether def `name` of the timer type `type` ends the timer it is called on, read from the def itself: its body calls
  # `cancel` on a field whose declared type is crymbleui's scheduler (crymbleui's `Timer#cancel`:
  # `@scheduler.cancel(@id)`; `Scheduler#cancel` is how a timer ends). Expands to `true` or `false`, inside a def only
  # (a type's fields are known there). A def that ends nothing (one that reads, one that cancels another field) is
  # `false`, so the handle it was called on stays (Calls#answered_timer); a def that ended a timer some other way would
  # be `false` too, its handle kept until the app's end - where a second cancel then stops nothing, as crymbleui's does
  macro ends_timer?(type, name)
    {%
      t = type.resolve
      d = t.methods.find { |m| m.name.stringify == name }
      body = d.body
      exprs = body.is_a?(Expressions) ? body.expressions : [body]
      schedulers = t.instance_vars.select { |v| v.type == ::CrymbleUI::Scheduler.resolve }.map { |v| "@#{v.name}" }
      ends = exprs.any? do |e|
        e.is_a?(Call) && e.name.stringify == "cancel" && e.receiver.is_a?(InstanceVar) &&
          schedulers.includes?(e.receiver.stringify)
      end
    %}
    {{ends}}
  end

  macro derive(element, compose, paint, query, command, answers)
    {%
      # ---- the defs of each set: every public def of its owners, in owner and source order ----
      sets = [{"element", element}, {"compose", compose}, {"paint", paint}, {"query", query}, {"command", command}]
      defs = [] of ASTNode
      sets.each do |set|
        set[1].each do |o|
          o.resolve.methods.each do |m|
            defs << {set[0], m, nil} if m.visibility == :public
          end
          # a query owner's CLASS defs (crymbleui's process-wide state, `Theme.set`): calls named `<Owner>.<def>`
          if set[0] == "query"
            o.resolve.class.methods.each { |m| defs << {set[0], m, o.resolve.class} if m.visibility == :public }
          end
        end
      end
      # what the foreign side answers: read for the types they name (below), no plan, no line
      answered = [] of ASTNode
      answers.each do |o|
        o.resolve.methods.each { |m| answered << {"answer", m, nil} if m.visibility == :public }
      end

      # ---- the widget classes and their properties (a handle's writes and reads) ----
      # every class an element def returns, then each of its ancestors up to Widget, in the order first named; a class's
      # setters are its OWN public `x=(value : T)` (one parameter) and those of the modules it includes itself (between
      # it and its superclass among its ancestors; a name the class defines is the class's): each one with a
      # restriction that resolves here is a property (with its getter `x`, else `x?`, of the nearest of the class and its
      # ancestors that defines one, when that one and each subclass's own can be called from outside), any other is a
      # `skip` with why - none named here (one naming a type nested in its class), none at all, or two setters of one
      # name (an overload: which would a handle's `set_x` write?), also one above it of another type or of a type named
      # in its class only (the class's handle keeps the one above)
      classes = [] of TypeNode
      defs.each do |d|
        rt = d[1].return_type
        if (d[0] == "element" || d[0] == "compose") && !rt.is_a?(Nop) && rt.resolve? && rt.resolve <= ::CrymbleUI::Widget
          ([rt.resolve] + rt.resolve.ancestors).each do |a|
            classes << a if a.class? && a <= ::CrymbleUI::Widget && !classes.includes?(a)
          end
        end
      end
      setters = [] of ASTNode # {class, its setter, its value's type, its getter or nil, the getter's type}
      skipped = [] of ASTNode # {class, the setter's name, why it is no property}
      classes.each do |c|
        mine = c.methods.select { |m| m.visibility == :public }
        past = false
        c.ancestors.each do |a|
          past = true if a == c.superclass
          if !past && a.module?
            a.methods.each { |m| mine << m if m.visibility == :public && !c.methods.any? { |x| x.name == m.name } }
          end
        end
        own = mine.select { |m| m.name =~ /^[a-z_][a-zA-Z0-9_]*=$/ && m.args.size == 1 }
        seen = [] of String
        own.each do |m|
          if !seen.includes?(m.name.stringify)
            seen << m.name.stringify
            twice = own.select { |x| x.name == m.name }
            r = m.args[0].restriction
            if twice.size > 1
              skipped << {c, m.name.stringify, "#{twice.size} setters: a property is one setter"}
            elsif r.is_a?(Nop)
              skipped << {c, m.name.stringify, "its value has no type restriction"}
            elsif !r.resolve?
              skipped << {c, m.name.stringify, "#{r} names no type outside its class"}
            elsif above = c.superclass.ancestors.unshift(c.superclass).find { |a| a.methods.any? { |x| x.name == m.name && x.visibility == :public && x.args.size == 1 && !x.args[0].restriction.is_a?(Nop) && (!x.args[0].restriction.resolve? || x.args[0].restriction.resolve != r.resolve) } }
              # a type the one above names in its class only is another type, as far as the dump can tell
              ar = above.methods.find { |x| x.name == m.name && x.visibility == :public && x.args.size == 1 && !x.args[0].restriction.is_a?(Nop) && (!x.args[0].restriction.resolve? || x.args[0].restriction.resolve != r.resolve) }.args[0].restriction
              skipped << {c, m.name.stringify, "#{above.name.stringify.gsub(/^(::)?(CrymbleUI|CrymbleUIHost)::/, "").gsub(/::/, "").id}##{m.name} takes #{ar.resolve? ? "another type".id : "#{ar}, a type named in its class only".id}: a property is one setter"}
            else
              gn = m.name.stringify[0..-2]
              # the getter `w.x` calls is the nearest def, and a subclass's own as well (`w` is any of them): none when one
              # of those cannot be called or typed from outside, or a subclass's returns another type
              g = nil
              ([c] + c.ancestors).each do |a|
                g = a.methods.find { |x| x.name == gn && x.args.empty? && !x.block_arg } || a.methods.find { |x| x.name == gn + "?" && x.args.empty? && !x.block_arg } unless g
              end
              ([g] + c.all_subclasses.map { |sc| sc.methods.find { |x| g && x.name == g.name && x.args.empty? && !x.block_arg } }).each do |x|
                g = nil if g && x && (x.visibility != :public || x.return_type.is_a?(Nop) || !x.return_type.resolve? || !(x.return_type.resolve <= g.return_type.resolve))
              end
              setters << {c, m, r.resolve, g, g ? g.return_type.resolve : nil}
            end
          end
        end
      end

      # ---- the types they name, through unions, Arrays and Procs; value structs add their own defs ----
      scal = {"String" => "str", "Int32" => "i32", "UInt8" => "u8", "Bool" => "bool", "Float64" => "f64"}
      # crymbleui's USER DATA (`Widget#user_data`, the app's data hung on a widget; crymbleui never reads it): its type,
      # read from the getter, is the `userdata` kind - the foreign side's own, which never crosses by bytes (Crystal
      # makes no Symbol at run time): an element given some closes with the handle slot instead (dump_format.md)
      ud = ::CrymbleUI::Widget.methods.find { |m| m.name == "user_data" && m.args.empty? && !m.return_type.is_a?(Nop) }
      ud = ud ? ud.return_type.resolve : nil
      bases = {} of String => String # a single type (no union, no Array, no Proc) => its kind, or "!" + why not
      structs = [] of TypeNode       # value structs with a wire constructor, in the order first named
      ctors = {} of String => ASTNode  # a value struct's fields: its wire constructor's parameters that cross
      fkinds = {} of String => ASTNode # their kinds
      oneway = {} of String => String  # a value struct that crosses toward the foreign side only => why
      enums = [] of TypeNode
      waits = {} of String => ASTNode  # a value struct not decided yet => the structs and enums it waits for
      blocked = {} of String => String # a value struct a field keeps from a kind (a cycle, a field of no kind) => why
      seen = {} of String => Bool
      done = 0
      (0..8).each do |pass|
        todo = [] of TypeNode
        (pass == 0 ? defs + answered : defs[done..-1]).each do |d|
          sname = d[0]
          m = d[1]
          m.args.each { |a| todo << a.restriction.resolve unless a.restriction.is_a?(Nop) }
          if m.block_arg && m.block_arg.restriction.is_a?(ProcNotation)
            br = m.block_arg.restriction
            (br.inputs || [] of ASTNode).each { |i| todo << i.resolve }
            todo << br.output.resolve unless br.output.is_a?(Nop)
          end
          todo << m.return_type.resolve unless m.return_type.is_a?(Nop) || sname == "element" || sname == "compose" || sname == "paint"
        end
        if pass == 0
          # a property's types (a Proc is never one: its inputs are not looked into)
          setters.each do |s|
            todo << s[2] unless s[2].stringify.includes?("Proc(")
            todo << s[4] if s[4] && !s[4].stringify.includes?("Proc(")
          end
        end
        done = defs.size
        # flatten: a union's members, an Array's item, a Proc's inputs and output
        (0..6).each do |depth|
          more = [] of TypeNode
          todo.each do |t|
            if t.union?
              t.union_types.each { |x| more << x }
            elsif t.name(generic_args: false) == "Array" || t.name(generic_args: false) == "Set"
              more << t.type_vars[0]
            elsif t.name.starts_with?("Proc(")
              t.type_vars[0].type_vars.each { |x| more << x }
              more << t.type_vars[1]
            elsif !seen[t.stringify]
              seen[t.stringify] = true
              k = nil
              if scal[t.stringify]
                k = scal[t.stringify]
              elsif t == ::Time::Span
                k = "span"
              elsif t == ::Nil
                k = "nil"
              elsif t == ::CrymbleUIHost::ForeignData
                k = "foreign"
              elsif t == ::CrymbleUIHost::ForeignDecoration
                k = "decoration"
              elsif t == ::CrymbleUIHost::GridLens
                k = "grid"
              elsif t == ::CrymbleUIHost::ThemeName
                # a name of crymbleui's theme registry: an enum whose members the dump reads from the registry
                k = "enum:ThemeName"
              elsif t == ::CrymbleUI::DragData
                k = "drag"
              elsif t == ud
                k = "userdata"
              elsif t.name(generic_args: false) == "CrymbleUI::Source"
                # A BINDING (crymbleui's `bind:`, a Source the widget adopts and writes): the kind of its value, which
                # must be one a value crosses as - a scalar, or an enum or value struct derived already
                v = t.type_vars[0]
                vk = scal[v.stringify] || bases[v.stringify]
                if vk && (scal[v.stringify] || vk.starts_with?("enum:") || vk.starts_with?("struct:"))
                  k = "bind:" + vk
                else
                  k = "!" + t.stringify.gsub(/(::)?CrymbleUI::/, "") + " has no wire kind (a Source of no value kind)"
                end
              elsif t == ::CrymbleUI::Timer
                # a running timer as crymbleui answers it (`App#every`): its public defs are calls on it, as a value
                # struct's are (`Timer#cancel`)
                k = "timer"
                t.methods.each { |m| defs << {"method", m, t} if m.visibility == :public && m.name != "initialize" }
              elsif t < ::Enum
                enums << t
                k = "enum:" + t.name.stringify.gsub(/^(::)?(CrymbleUI|CrymbleUIHost)::/, "").gsub(/::/, "")
              elsif t <= ::CrymbleUI::Widget
                k = "el"
              elsif t == ::Bytes
                k = "bytes"
              elsif t < ::Struct && !t.abstract?
                # THE WIRE CONSTRUCTOR (docs/dump_format.md, "The wire constructor"): the public `initialize` (no splat)
                # each of whose parameters is EITHER a field - a public getter of its name and declared type exists,
                # and the type is wired: a scalar, bytes, an enum or a value struct derived already, each also
                # nilable - OR optional without a getter of its name (omitted: its default applies); one field at
                # least. Among several, the one whose parameters are all scalar fields (Rect(x, y, width, height),
                # not (position : Vec2, size : Size)); still several, or none: no kind. A value is read through it
                # by name and written through the same getters (Vec2(Float64, Float64), not Vec2(Int32, Int32))
                cands = [] of ASTNode # {its initialize, its fields, all scalar fields, its omitted parameters}
                undecided = [] of TypeNode
                t.methods.each do |c|
                  if c.name == "initialize" && c.visibility == :public && c.splat_index == nil && !c.double_splat && !c.args.empty?
                    ok = true
                    flds = [] of ASTNode
                    omitted = [] of String
                    scalar = true
                    c.args.each do |a|
                      r = a.restriction
                      named = t.methods.any? { |g| g.name == a.name && g.args.empty? && !g.block_arg && g.visibility == :public }
                      rt = r.is_a?(Nop) ? nil : r.resolve
                      typed = rt && t.methods.any? { |g| g.name == a.name && g.args.empty? && !g.block_arg && g.visibility == :public && !g.return_type.is_a?(Nop) && g.return_type.resolve == rt }
                      wired = false
                      if typed
                        ms = rt.union? ? rt.union_types.reject { |x| x == ::Nil } : [rt]
                        if ms.size == 1
                          b = ms[0]
                          if scal[b.stringify] || b == ::Bytes
                            wired = true
                          elsif b == t
                            blocked[t.stringify] = "its field " + a.name.stringify + " is of its own type: a cycle"
                          elsif b < ::Enum || (b < ::Struct && !b.abstract? && b != ::Time::Span)
                            bk = bases[b.stringify]
                            if bk == nil
                              # it waits for this struct (through the structs it waits for, in turn): a cycle, which no
                              # wait decides - none is read before the others, so this field is none, and each member
                              # says the cycle, from itself
                              reach = [b.stringify]
                              from = {b.stringify => ""} # a struct reached => the struct whose field reached it
                              (0..9).each do |_|
                                nxt = [] of String
                                reach.each do |x|
                                  if bases[x] == nil
                                    (waits[x] || [] of String).each do |y|
                                      if from[y] == nil
                                        from[y] = x
                                        nxt << y
                                      end
                                    end
                                  end
                                end
                                nxt.each { |y| reach << y }
                              end
                              if from[t.stringify] != nil
                                back = [] of String # b, ..., the struct whose field names t
                                cur = from[t.stringify]
                                (0..9).each do |_|
                                  if cur != ""
                                    back.unshift(cur)
                                    if cur == b.stringify
                                      cur = ""
                                    else
                                      cur = from[cur]
                                    end
                                  end
                                end
                                ring = [t.stringify] + back
                                ring.each_with_index do |mem, mi|
                                  path = [] of String
                                  (0..ring.size).each { |pj| path << ring[(mi + pj) % ring.size].gsub(/(::)?CrymbleUI::/, "") }
                                  blocked[mem] = "its fields lead back to it: " + path.join(" -> ")
                                end
                              else
                                undecided << b
                              end
                            elsif bk.starts_with?("enum:") || bk.starts_with?("struct:")
                              wired = true
                            else
                              blocked[t.stringify] = blocked[t.stringify] || ("its field " + a.name.stringify + " has no kind: " + bk[1..])
                            end
                          end
                        end
                      end
                      scalar = false unless wired && scal[rt.stringify]
                      if wired
                        flds << a
                      elsif !named && !a.default_value.is_a?(Nop)
                        omitted << a.name.stringify
                      else
                        ok = false
                      end
                    end
                    cands << {c, flds, scalar, omitted} if ok && !flds.empty?
                  end
                end
                plain = cands.select { |c| c[2] }
                if plain.empty? && !undecided.empty?
                  # a field's struct or enum is not derived yet, and the choice may hang on it: this struct again, after it
                  undecided.each { |x| more << x }
                  waits[t.stringify] = undecided.map(&.stringify)
                  more << t
                  seen[t.stringify] = false
                  k = "?"
                else
                  chosen = plain.size == 1 ? plain : (plain.empty? ? cands : plain)
                  if chosen.size == 1
                    c0 = chosen[0]
                    nm0 = t.name.stringify.gsub(/^(::)?(CrymbleUI|CrymbleUIHost)::/, "").gsub(/::/, "")
                    structs << t
                    ctors[t.stringify] = c0[1]
                    k = "struct:" + nm0
                    fnames = c0[1].map(&.name.stringify)
                    fk = [] of String
                    c0[1].each do |a|
                      rt = a.restriction.resolve
                      b = rt.union? ? rt.union_types.reject { |x| x == ::Nil }[0] : rt
                      bk = scal[b.stringify] || (b == ::Bytes ? "bytes" : bases[b.stringify])
                      fk << (rt.nilable? ? "opt:" + bk : bk)
                      # a field of a struct that crosses toward the foreign side only makes this one so too
                      oneway[nm0] = oneway[nm0] || ("its field " + a.name.stringify + " is a " + bk[7..]) if bk.starts_with?("struct:") && oneway[bk[7..]]
                    end
                    fkinds[t.stringify] = fk
                    oneway[nm0] = "its constructor's " + c0[3].join(", ") + " " + (c0[3].size == 1 ? "has" : "have") + " no getter" unless c0[3].empty?
                    t.methods.each do |m|
                      nm = m.name.stringify
                      native = nm == "initialize" || (fnames.includes?(nm) && m.args.empty?) || (nm.ends_with?("=") && fnames.includes?(nm[0..-2]))
                      defs << {"method", m, t} if m.visibility == :public && !native
                    end
                    t.class.methods.each do |m|
                      # zero-argument class defs returning the struct are its constants (below), the rest are calls
                      const = m.args.empty? && !m.block_arg && !m.return_type.is_a?(Nop) && m.return_type.resolve == t
                      defs << {"method", m, t.class} if m.visibility == :public && !const && m.name != "new" && m.name != "allocate"
                    end
                  elsif chosen.empty? && blocked[t.stringify]
                    k = "!" + t.stringify.gsub(/(::)?CrymbleUI::/, "") + " has no wire kind (" + blocked[t.stringify] + ")"
                  elsif chosen.empty?
                    k = "!" + t.stringify.gsub(/(::)?CrymbleUI::/, "") + " has no wire kind (no public initialize of fields that are its getters)"
                  else
                    k = "!" + t.stringify.gsub(/(::)?CrymbleUI::/, "") + " has no wire kind (" + chosen.size.stringify + " wire constructors: " + chosen.map { |c| c[0].args.map(&.name).join(", ") }.join("; ") + ")"
                  end
                end
              else
                k = "!" + t.stringify.gsub(/(::)?CrymbleUI::/, "") + " has no wire kind"
              end
              bases[t.stringify] = k unless k == "?"
            end
          end
          todo = more
        end
        raise "derive: types nest deeper than the derivation reads (7 levels)" unless todo.empty?
      end
      raise "derive: value structs name further structs beyond the derivation's 9 passes" unless done == defs.size

      # ---- the kind of a declared type: {kind or "!" + why not, its wire type (the member that crosses), nilable} ----
      kinds = {} of String => ASTNode
      all_types = [] of TypeNode
      defs.each do |d|
        m = d[1]
        m.args.each { |a| all_types << a.restriction.resolve unless a.restriction.is_a?(Nop) }
        if m.block_arg && m.block_arg.restriction.is_a?(ProcNotation)
          br = m.block_arg.restriction
          (br.inputs || [] of ASTNode).each { |i| all_types << i.resolve }
          all_types << br.output.resolve unless br.output.is_a?(Nop)
        end
        all_types << m.return_type.resolve unless m.return_type.is_a?(Nop) || d[0] == "element" || d[0] == "compose" || d[0] == "paint"
      end
      setters.each { |s| all_types << s[2]; all_types << s[4] if s[4] }
      all_types.each do |t|
        if !kinds[t.stringify]
          members = [] of TypeNode # a union's members, an aliased union's flattened in (ThemeColor?)
          (t.union? ? t.union_types : [t]).each { |y| (y.union? ? y.union_types : [y]).each { |x| members << x } }
          nonnil = members.reject { |x| x == ::Nil }
          parts = [] of String # each non-nil member's kind
          nonnil.each do |x|
            # peel Arrays and Sets (at most three deep), then the base: a Proc's kind from its inputs' kinds
            pre = ""
            b = x
            (0..2).each do |i|
              if b.name(generic_args: false) == "Array"
                pre = pre + "arr:"
                b = b.type_vars[0]
              elsif b.name(generic_args: false) == "Set"
                pre = pre + "set:"
                b = b.type_vars[0]
              end
            end
            bk = nil
            if b.name(generic_args: false) == "Array"
              bk = "!" + x.stringify + " nests Arrays too deep"
            elsif b.union?
              bk = "!" + x.stringify.gsub(/(::)?CrymbleUI::/, "") + " has a union inside"
            elsif b.name.starts_with?("Proc(")
              # its inputs' kinds and its output's, each a value: Arrays and Sets peeled, a union or another Proc none
              pk = [] of String
              (b.type_vars[0].type_vars + [b.type_vars[1]]).each do |i|
                ipre = ""
                ib = i
                (0..2).each do |_j|
                  if ib.name(generic_args: false) == "Array"
                    ipre = ipre + "arr:"
                    ib = ib.type_vars[0]
                  elsif ib.name(generic_args: false) == "Set"
                    ipre = ipre + "set:"
                    ib = ib.type_vars[0]
                  end
                end
                ik = (ib.union? || ib.name(generic_args: false) == "Array") ? nil : bases[ib.stringify]
                pk << ((ik && !ik.starts_with?("!") && ik != "el" && ik != "nil" && ik != "userdata" && !ik.starts_with?("cb(") && !ik.starts_with?("fn(") && !ik.starts_with?("bind:")) ? ipre + ik : "!")
              end
              ins = pk[0..-2]
              if b.type_vars[1] != ::Nil
                # a FUNCTION: crymbleui calls it for a value (multi-select combo_box's `summary:`), which the foreign side
                # answers through its `answer` callback
                if pk.includes?("!")
                  bk = "!a Proc returning " + b.type_vars[1].stringify.gsub(/(::)?CrymbleUI::/, "") + " whose inputs or answer have no wire kind (" + b.stringify.gsub(/(::)?CrymbleUI::/, "") + ")"
                else
                  bk = "fn(" + ins.join(",") + "->" + pk[-1] + ")"
                end
              elsif ins.includes?("!")
                bk = "!a Proc whose payload has no wire kind (" + b.stringify.gsub(/(::)?CrymbleUI::/, "") + ")"
              else
                bk = "cb(" + ins.join(",") + ")"
              end
            else
              bk = bases[b.stringify]
            end
            bk = "!a Proc inside an Array" if pre != "" && (bk.starts_with?("cb(") || bk.starts_with?("fn("))
            bk = "!user data inside an Array or a Set" if pre != "" && bk == "userdata"
            bk = "!a binding inside an Array or a Set" if pre != "" && bk.starts_with?("bind:")
            parts << ((bk.starts_with?("!") || pre == "") ? bk : pre + bk)
          end
          wired = [] of Int32
          parts.each_with_index { |p, i| wired << i unless p.starts_with?("!") }
          if nonnil.size == 0
            k = "nil"
            wt = ::Nil
            drop = nil
          elsif nonnil.size == 1
            k = parts[0]
            wt = nonnil[0]
            drop = nil
          elsif wired.size == 1
            k = parts[wired[0]] + "~" + nonnil.reject { |x| x == nonnil[wired[0]] }.map(&.stringify.gsub(/(::)?CrymbleUI::/, "")).join("|")
            wt = nonnil[wired[0]]
            drop = true
          elsif wired.size > 1
            k = "!a union of values (" + t.stringify.gsub(/(::)?CrymbleUI::/, "") + ")"
          else
            k = "!" + t.stringify.gsub(/(::)?CrymbleUI::/, "") + " has no wire kind"
          end
          if t.nilable? && nonnil.size > 0 && !k.starts_with?("!") && k != "userdata" # no nil tag: nothing crosses
            k = "opt:" + k
          end
          kinds[t.stringify] = {k, wt, t.nilable? && nonnil.size > 0}
        end
      end

      # ---- what cannot cross TOWARD crymbleui: a value struct with an omitted parameter (its wire constructor would
      # drop what that parameter holds), anywhere in a type but inside a Proc's payload. Its answers cross; a def,
      # block or property that takes one from the foreign side has no kind there ----
      inbound = {} of String => String # a declared type => why
      kinds.each do |t, info|
        b = info[0].split("~")[0]
        (0..3).each { |_i| b = b[4..] if b.starts_with?("opt:") || b.starts_with?("arr:") || b.starts_with?("set:") }
        inbound[t] = b[7..] + " crosses toward the foreign side only (" + oneway[b[7..]] + ")" if b.starts_with?("struct:") && oneway[b[7..]]
      end

      # ---- one plan per def: its op, each parameter's kind and slot, its block, its return, or why it is skipped ----
      plans = [] of ASTNode
      ops = {"element" => 0, "paint" => 0, "call" => 0}
      defs.each do |d|
        sname = d[0]
        m = d[1]
        recv = d[2]
        space = (sname == "element" || sname == "compose") ? "element" : (sname == "paint" ? "paint" : "call")
        op = ops[space]
        ops[space] = op + 1
        if space != "call" && op >= 0xFFFE
          raise "derive: #{space.id} op #{op} (#{m.name}) reaches u16 0xFFFE, which begins a build's bindings' values (BINDS; 0xFFFF ends a block's children and begins a build's writes): the stream's ops are u16 below it"
        end
        name = m.name.stringify
        why = nil
        why = "not a method name (an operator or a setter)" unless name =~ /^[a-z_][a-zA-Z0-9_]*[?!]?$/
        why = "takes a splat" if m.splat_index != nil || m.double_splat
        params = [] of ASTNode
        if recv && !(recv.stringify =~ /(\.class|:Module)$/)
          params << {nil, kinds[recv.stringify] || {"struct:" + recv.name.stringify.gsub(/^(::)?(CrymbleUI|CrymbleUIHost)::/, "").gsub(/::/, ""), recv, false}, true}
          ow = oneway[recv.name.stringify.gsub(/^(::)?(CrymbleUI|CrymbleUIHost)::/, "").gsub(/::/, "")]
          why = why || ("self: " + recv.name.stringify.gsub(/^(::)?(CrymbleUI|CrymbleUIHost)::/, "").gsub(/::/, "") + " crosses toward the foreign side only (" + ow + ")") if ow
        end
        m.args.each_with_index do |a, j|
          info = a.restriction.is_a?(Nop) ? {"!no type restriction", nil, false} : kinds[a.restriction.resolve.stringify]
          k = info[0]
          k = "!a Widget instance: the foreign side holds none" if k =~ /(^|:)el($|~)/
          # a call answers at once: nothing keeps a function's slot after it (a build's table does)
          k = "!a function argument of a call: only a build keeps a function's slot" if space == "call" && k =~ /(^|:)fn\(/
          # a binding is a build's: its Source is kept by its key across builds, its place is the build's
          k = "!a binding outside a build: only a build places one" if (space != "element" || recv) && k =~ /(^|:)bind:/
          k = "!" + inbound[a.restriction.resolve.stringify] if !k.starts_with?("!") && !a.restriction.is_a?(Nop) && inbound[a.restriction.resolve.stringify]
          req = a.default_value.is_a?(Nop)
          # user data is an element's optional argument only: what the element closes with, never a value
          k = "!user data (crymbleui's Widget#user_data) is the foreign side's own: only an element's optional argument takes it" if k == "userdata" && (space != "element" || req || recv)
          info = {k, info[1], info[2]}
          why = a.name.stringify + ": " + k[1..] if why == nil && req && k.starts_with?("!")
          params << {a, info, req}
        end
        bk = "none"
        if m.block_arg && !m.block_arg.restriction.is_a?(Nop)
          br = m.block_arg.restriction
          ins = (br.inputs || [] of ASTNode).map { |i| kinds[i.resolve.stringify][0] }
          out = br.output.is_a?(Nop) ? "nil" : kinds[br.output.resolve.stringify][0]
          if out == "nil"
            if ins.any? { |i| i.starts_with?("!") || i.starts_with?("opt:") || i =~ /(^|:)el$/ || i.starts_with?("cb(") || i.starts_with?("fn(") || i == "userdata" || i.starts_with?("bind:") }
              bk = "!"
              why = why || "its block's payload has no wire kind (" + br.stringify.gsub(/(::)?CrymbleUI::/, "") + ")"
            else
              bk = "cb(" + ins.join(",") + ")"
            end
          elsif ins.size > 0
            bk = "!"
            why = why || "its block takes arguments and returns a value (a function, not a build)"
          elsif out.starts_with?("!") || out.starts_with?("cb(") || out == "userdata" || out.starts_with?("bind:")
            bk = "!"
            why = why || "its block returns " + br.output.stringify.gsub(/(::)?CrymbleUI::/, "") + ", which has no wire kind"
          elsif inbound[br.output.resolve.stringify]
            bk = "!"
            why = why || "its block returns " + inbound[br.output.resolve.stringify]
          else
            bk = "ret:" + out
          end
        elsif m.block_arg || m.accepts_block?
          bk = "children"
          if space == "call"
            bk = "!"
            why = why || "an untyped block (a call builds nothing)"
          end
        end
        if space == "element"
          rt = m.return_type
          if rt.is_a?(Nop)
            ret = "-"
            why = why || "declares no return type"
          elsif rt.resolve == ::Nil
            # a STATEMENT: it places no widget (`on_closed`); its block, a hook, is kept as long as crymbleui keeps it
            ret = "nil"
            why = why || "a statement (declared : Nil) has no children: it places no widget" if bk == "children"
            why = why || "a statement (declared : Nil) has no block that returns a value: it places no widget" if bk.starts_with?("ret:")
            # what the foreign side's statement method takes: the required arguments and the block (its hook), once a name
            why = why || "a statement (declared : Nil) without a block: a statement is written for its block, its hook" if bk == "none"
            why = why || "a statement (declared : Nil) with an optional argument: its method takes its required arguments and its block" if params.any? { |q| !q[2] }
            why = why || "a statement (declared : Nil) with overloads: one method per statement" if defs.select { |e| e[0] == sname && e[1].name == m.name }.size > 1
          elsif !(rt.resolve <= ::CrymbleUI::Widget)
            ret = rt.resolve.stringify.gsub(/(::)?CrymbleUI::/, "").gsub(/ /, "")
            why = why || "returns " + ret + ", not a widget"
          else
            ret = rt.resolve.name.stringify.gsub(/^(::)?(CrymbleUI|CrymbleUIHost)::/, "").gsub(/::/, "")
          end
        elsif sname == "paint"
          rt = m.return_type
          ret = rt.is_a?(Nop) ? "-" : rt.resolve.stringify.gsub(/(::)?CrymbleUI::/, "").gsub(/ /, "")
          if ret == "Nil"
            ret = "nil"
          else
            why = why || (rt.is_a?(Nop) ? "declares no return type" : "answers " + ret + ": a query of the painting widget")
          end
        else
          rt = m.return_type
          if rt.is_a?(Nop)
            ret = "-"
            why = why || "declares no return type"
          else
            ret = kinds[rt.resolve.stringify][0]
            if ret.starts_with?("!") || ret.starts_with?("cb(") || ret =~ /(^|:)el($|~)/ || ret == "userdata" || ret =~ /(^|:)bind:/
              why = why || "returns " + rt.resolve.stringify.gsub(/(::)?CrymbleUI::/, "") + ", which has no wire kind"
              ret = "!"
            elsif ret.includes?("~")
              why = why || "returns " + rt.resolve.stringify.gsub(/(::)?CrymbleUI::/, "") + ", of which the wire carries one member"
            end
          end
        end
        raise "derive: #{name} has #{params.size} parameters; a setter slot is a u8 below 0xFF and its mask 64 bits" if params.size > 62
        cname = recv ? recv.stringify.gsub(/(\.class|:Module)$/, "").gsub(/^(::)?(CrymbleUI|CrymbleUIHost)::/, "").gsub(/::/, "") + "." + name : name
        # a query owner's class def is named by the owner's own name (`Global::Theme.set` is `Theme.set`)
        cname = recv.stringify.gsub(/(\.class|:Module)$/, "").split("::").last + "." + name if recv && sname == "query"
        plans << {sname, op, m, params, bk, ret, why, recv, cname}
      end
      names = (structs + enums).map(&.name.stringify.gsub(/^(::)?(CrymbleUI|CrymbleUIHost)::/, "").gsub(/::/, ""))
      names << "ThemeName" if bases["CrymbleUIHost::ThemeName"]
      names.each { |n| raise "derive: two value types are named #{n} in the dump" if names.select { |x| x == n }.size > 1 }

      # ---- the properties: a setter whose value has a kind a handle can send (a value: no block, widget, custom
      # widget's data or grid), with its getter's kind when that is one too ----
      value_kind = {} of String => Bool
      kinds.each { |t, info| value_kind[t] = !info[0].starts_with?("!") && info[0] != "nil" && info[0] != "userdata" && !(info[0] =~ /(^|:|\()(cb\(|fn\(|el($|~|,|\))|foreign|decoration|grid|bind:)/) }
      cindex = {} of String => Int32
      classes.each_with_index { |c, i| cindex[c.stringify] = i }
      props = [] of ASTNode # {class index, setter, its kind info, getter or nil, its kind info}
      setters.each do |s|
        if inbound[s[2].stringify]
          skipped << {s[0], s[1].name.stringify, inbound[s[2].stringify]}
        elsif value_kind[s[2].stringify]
          g = s[4] && value_kind[s[4].stringify] ? s[3] : nil
          props << {cindex[s[0].stringify], s[1], kinds[s[2].stringify], g, g ? kinds[s[4].stringify] : nil}
        else
          skipped << {s[0], s[1].name.stringify, "#{s[2]} has no value kind"}
        end
      end
      cnames = classes.map(&.name.stringify.gsub(/^(::)?(CrymbleUI|CrymbleUIHost)::/, "").gsub(/::/, ""))
      cnames.each { |n| raise "derive: two widget classes are named #{n} in the dump" if cnames.select { |x| x == n }.size > 1 }
      parents = classes.map { |c| cindex[c.superclass.stringify] || -1 }
      # each element op's class (-1: an op that is not offered, or returns no class of the list)
      elclass = [] of ASTNode
      plans.each do |p|
        elclass << {p[1], cindex[p[2].return_type.resolve.stringify]} if (p[0] == "element" || p[0] == "compose") && !p[6]
      end
    %}

    # ---- the dump ----
    module Vocabulary
      def self.text(io : IO) : Nil
        io << {{"# crymbleui vocabulary (crymbleui-host, derive.cr): element " + element.map(&.stringify.gsub(/^::/, "")).join(", ") +
                  "; compose " + compose.map(&.stringify.gsub(/^::/, "")).join(", ") + "; paint " + paint.map(&.stringify.gsub(/^::/, "")).join(", ") + "; query " + query.map(&.stringify.gsub(/^::/, "")).join(", ") +
                  "; command " + command.map(&.stringify.gsub(/^::/, "")).join(", ") + "; answers " + answers.map(&.stringify.gsub(/^::/, "")).join(", ") + "\n"}}
        io << "wire " << ::CrymbleUIHost::WIRE_REVISION << "\n"
        # the callbacks the foreign side hands over, as this host reads them: the fields of its struct, in order
        {% verbatim do %}
          io << {{ "callbacks " + ::LibCrymbleUI::Callbacks.instance_vars.map(&.name.stringify).join(" ") + "\n" }}
        {% end %}
        io << "version " << ::CrymbleUI::VERSION << "\n"
        {% for t in structs %}
          io << "struct {{t.name.stringify.gsub(/^(::)?(CrymbleUI|CrymbleUIHost)::/, "").gsub(/::/, "").id}}"
          {% for a, i in ctors[t.stringify] %}
            io << " {{a.name}}:{{fkinds[t.stringify][i].id}}"
            # a default is written as the literal the foreign side reads (nil, a number, a bool); any other (a string, a
            # struct, an enum, bytes) is not written, and the field is an argument there (dump_format.md, "Values")
            {% if a.default_value.is_a?(NilLiteral) %}
              io << "=nil"
            {% elsif !a.default_value.is_a?(Nop) && ["i32", "u8", "f64", "bool"].includes?(fkinds[t.stringify][i]) %}
              io << "="
              ::CrymbleUIHost.value_text(io, ({{a.default_value}}).as({{a.restriction.resolve}}))
            {% end %}
          {% end %}
          io << "\n"
          # a struct that crosses toward the foreign side only: there it is read, never built (dump_format.md, "The wire
          # constructor")
          {% if why = oneway[t.name.stringify.gsub(/^(::)?(CrymbleUI|CrymbleUIHost)::/, "").gsub(/::/, "")] %}
            io << {{"  oneway " + why + "\n"}}
          {% end %}
          {% for m in t.class.methods %}
            # a constant likewise: written when each of its fields is a number or a bool (not nilable)
            {% if m.visibility == :public && m.args.empty? && !m.block_arg && !m.return_type.is_a?(Nop) && m.return_type.resolve == t &&
                    fkinds[t.stringify].all? { |fk| ["i32", "u8", "f64", "bool"].includes?(fk) } %}
              io << "  const {{m.name}}"
              %v = {{t}}.{{m.name}}
              {% for a in ctors[t.stringify] %}
                io << " "
                ::CrymbleUIHost.value_text(io, %v.{{a.name}})
              {% end %}
              io << "\n"
            {% end %}
          {% end %}
        {% end %}
        {% for e in enums %}
          io << {{(e.annotation(Flags) ? "flags " : "enum ") + e.name.stringify.gsub(/^(::)?(CrymbleUI|CrymbleUIHost)::/, "").gsub(/::/, "")}}
          {% for c in e.constants %}
            io << " {{c}}=" << {{e}}::{{c}}.value
          {% end %}
          io << "\n"
        {% end %}
        {% if bases["CrymbleUIHost::ThemeName"] %}
          # the theme registry's names, read now: their places are what crosses
          io << "enum ThemeName"
          ::CrymbleUIHost::ThemeName.names.each_with_index { |n, i| io << ' ' << n << '=' << i }
          io << "\n"
        {% end %}
        {% last_compose = nil %}
        {% for p, i in plans %}
          {% if p[0] == "compose" %}
            {% last_compose = i %}
          {% end %}
        {% end %}
        {% for p, i in plans %}
          {% if p[6] %}
            io << {{"skip " + p[0] + " " + p[1].stringify + " " + p[8] + " " + p[4] + " " + p[5] + " " + p[6]}} << "\n"
          {% else %}
            io << {{"call " + p[0] + " " + p[1].stringify + " " + p[8] + " " + p[4] + " " + p[5]}} << "\n"
          {% end %}
          {% for q in p[3] %}
            {% a = q[0] %}
            {% if a == nil %}
              io << {{"  arg self " + q[1][0] + " req"}} << "\n"
            {% elsif q[1][0].starts_with?("!") %}
              io << {{"  omit " + a.name.stringify + " " + (a.restriction.is_a?(Nop) ? "-" : a.restriction.resolve.stringify.gsub(/(::)?(CrymbleUI|CrymbleUIHost)::/, "").gsub(/ /, "")) +
                        (q[2] ? " req " : " opt ") + q[1][0][1..]}} << "\n"
            {% elsif q[2] %}
              io << {{"  arg " + a.name.stringify + " " + q[1][0] + " req"}} << "\n"
            {% else %}
              io << {{"  arg " + a.name.stringify + " " + q[1][0] + " opt " + a.default_value.stringify.gsub(/\n */, " ")}} << "\n"
            {% end %}
          {% end %}
          {% if i == last_compose %}
            # the block builders the compose owners' derivation found not composable, each with why (composites.cr)
            {% for o in compose %}
              {% if o.resolve.has_constant?("NOT_COMPOSABLE") %}
                {% for r in o.resolve.constant("NOT_COMPOSABLE") %}
                  io << {{"skip compose " + r[0] + " " + r[1]}} << "\n"
                {% end %}
              {% end %}
            {% end %}
          {% end %}
        {% end %}
        {% for c, ci in classes %}
          io << {{"class " + cnames[ci] + " " + (parents[ci] < 0 ? "-" : cnames[parents[ci]])}} << "\n"
          {% for q in props %}
            {% if q[0] == ci %}
              io << {{"  prop " + q[1].name.stringify[0..-2] + " " + q[2][0] + (q[3] ? " " + q[4][0] : "")}} << "\n"
            {% end %}
          {% end %}
          {% for q in skipped %}
            {% if cindex[q[0].stringify] == ci %}
              io << {{"  skip " + q[1] + " " + q[2]}} << "\n"
            {% end %}
          {% end %}
        {% end %}
        # the matrices' adapter, its defs by their shape (matrix.cr, GridAdapter.adapter_defs) and its constants
        ::CrymbleUIHost::GridAdapter.grid_lines(io)
      end

      # The whole dump, and its FNV-1a 64 (the boundary's header carries it: docs/dump_format.md, "The handshake")
      class_getter dump : String { String.build { |io| text(io) } }
      class_getter hash : UInt64 { ::CrymbleUIHost.hash_of(dump) }
    end

    # ---- the struct kinds' wire (wire.cr reads every other kind) ----
    module ::CrymbleUIHost::Wire
      {% for t in structs %}
        {% c = ctors[t.stringify] %}
        # by name: an omitted parameter keeps its default
        def self.read_struct(r : ::CrymbleUIHost::Reader, t : {{t}}.class) : {{t}}
          {{t}}.new({% for a in c %}{{a.name}}: read(r, {{a.restriction.resolve}}), {% end %})
        end

        def self.check_struct(r : ::CrymbleUIHost::Reader, t : {{t}}.class) : Nil
          {% for a in c %}check(r, {{a.restriction.resolve}}); {% end %}
        end

        def self.write_struct(w : ::CrymbleUIHost::Writer, v : {{t}}) : Nil
          {% for a in c %}write(w, v.{{a.name}}, {{a.restriction.resolve}}); {% end %}
        end
      {% end %}
    end

    # ---- the widget classes and their properties: a handle's class test, and its writes and reads by number (a
    # property's number is its place among the dump's `prop` lines, a class's among its `class` lines) ----
    module Props
      # how many properties the dump lists
      COUNT = {{props.size}}_u32
      # each class's parent (-1: Widget, the root)
      PARENT = {{parents.empty? ? "[] of Int32".id : parents}}
      # each property's class
      CLASS = {{props.empty? ? "[] of Int32".id : props.map { |q| q[0] }}}

      # Whether `w` is of class `c` (its class or a subclass of it)
      def self.is?(w : ::CrymbleUI::Widget, c : Int32) : Bool
        case c
        {% for k, ci in classes %}
          when {{ci}} then w.is_a?({{k}})
        {% end %}
        else false
        end
      end

      # Whether class `c` is class `ancestor` or below it
      def self.within?(c : Int32, ancestor : Int32) : Bool
        while c >= 0
          return true if c == ancestor
          c = PARENT[c]
        end
        false
      end

      # The class element op `op` places (-1: none of the list)
      def self.of_element(op : Int32) : Int32
        case op
        {% for e in elclass %}
          when {{e[0]}} then {{e[1] == nil ? -1 : e[1]}}
        {% end %}
        else -1
        end
      end

      # The name of property `p` (`Button#text=`), for a refusal
      def self.name(p : Int32) : String
        case p
        {% for q, i in props %}
          when {{i}} then {{cnames[q[0]] + "#" + q[1].name.stringify}}
        {% end %}
        else "property #{p}"
        end
      end

      # Read past property `p`'s value, refusing what does not decode
      def self.check(p : Int32, r__ : ::CrymbleUIHost::Reader) : Nil
        case p
        {% for q, i in props %}
          when {{i}} then ::CrymbleUIHost::Wire.check(r__, {{q[2][1]}}{% if q[2][2] %}?{% end %})
        {% end %}
        else r__.refuse("no property #{p} (the vocabulary has #{COUNT})")
        end
      end

      # Write property `p` of `w` with the value read from `r__` (its check passed); false when `w` is not of the
      # property's class
      def self.write(w : ::CrymbleUI::Widget, p : Int32, r__ : ::CrymbleUIHost::Reader) : Bool
        case p
        {% for q, i in props %}
          when {{i}}
            return false unless x = w.as?({{classes[q[0]]}})
            x.{{q[1].name}}(::CrymbleUIHost::Wire.read(r__, {{q[2][1]}}{% if q[2][2] %}?{% end %}))
        {% end %}
        else raise ::CrymbleUIHost::Refusal.new("no property #{p} (the vocabulary has #{COUNT})")
        end
        true
      end

      # Property `p` of `w` written into `w__` by its getter's kind; false when `w` is not of its class. A property
      # without a getter is refused
      def self.read(w : ::CrymbleUI::Widget, p : Int32, w__ : ::CrymbleUIHost::Writer) : Bool
        case p
        {% for q, i in props %}
          when {{i}}
            {% if q[3] %}
              return false unless x = w.as?({{classes[q[0]]}})
              ::CrymbleUIHost::Wire.write(w__, x.{{q[3].name}}, {{q[4][1]}}{% if q[4][2] %}?{% end %})
            {% else %}
              raise ::CrymbleUIHost::Refusal.new({{cnames[q[0]] + "#" + q[1].name.stringify[0..-2]}} + " has no getter")
            {% end %}
        {% end %}
        else raise ::CrymbleUIHost::Refusal.new("no property #{p} (the vocabulary has #{COUNT})")
        end
        true
      end
    end

    # ---- check and replay, one pair per offered def ----
    {% for space in ["element", "paint", "call"] %}
      {% mine = plans.select { |p| space == "call" ? (p[0] != "element" && p[0] != "compose" && p[0] != "paint") : (p[0] == space || (space == "element" && p[0] == "compose")) } %}
      module {{space.capitalize.id}}Replay
        {% if space != "call" %}
          # A block's children: ops until END_CHILDREN
          def check_{{space.id}}_list(r__ : ::CrymbleUIHost::Reader, depth__ : Int32) : Nil
            r__.refuse("nested deeper than #{::CrymbleUIHost::MAX_DEPTH} blocks") if depth__ > ::CrymbleUIHost::MAX_DEPTH
            until (op__ = r__.u16) == ::CrymbleUIHost::END_CHILDREN
              check_{{space.id}}(op__.to_i32, r__, depth__)
            end
          end

          def replay_{{space.id}}_list(r__ : ::CrymbleUIHost::Reader) : Nil
            until (op__ = r__.u16) == ::CrymbleUIHost::END_CHILDREN
              replay_{{space.id}}(op__.to_i32, r__)
            end
          end
        {% end %}

        # The name of op `op` when it is a statement (an element def declared `: Nil`: it places no widget), else nil: a
        # block's value that must be a widget asks (a block's list, the root and a cell refuse one by its depth)
        def statement(op : Int32) : String?
          {% sts = mine.select { |p| p[6] == nil && p[0] == "element" && p[5] == "nil" } %}
          {% if sts.empty? %}
            nil
          {% else %}
            case op
            {% for p in sts %}
              when {{p[1]}} then {{p[8]}}
            {% end %}
            else nil
            end
          {% end %}
        end

        {% if space == "element" %}
          # The name of op `op` when its block's value is the one widget it makes (`ret:el`: an unplaced element), else
          # nil: at the build's own level it places none, as Crystal's `Button.new(..)` in `App#build` - no root
          def unplaced_op(op : Int32) : String?
            {% els = mine.select { |p| p[6] == nil && p[0] == "element" && p[4] == "ret:el" } %}
            {% if els.empty? %}
              nil
            {% else %}
              case op
              {% for p in els %}
                when {{p[1]}} then {{p[8]}}
              {% end %}
              else nil
              end
            {% end %}
          end

          # The builder of element op `op`, as the dump names it (a refusal's words); nil for no element op
          def element_name(op : Int32) : String?
            case op
            {% for p in mine %}
              when {{p[1]}} then {{p[0] == "compose" ? p[8] + " (a composite's)" : p[8]}}
            {% end %}
            else nil
            end
          end
        {% end %}

        # A block's value: an Array by count, an element (`el`) replayed in place, anything else by wire.cr
        def check_value(r__ : ::CrymbleUIHost::Reader, t : T.class, depth__ : Int32) : Nil forall T
          {% verbatim do %}
            {% if T.name(generic_args: false) == "Array" %}
              r__.refuse("nested deeper than #{::CrymbleUIHost::MAX_DEPTH} blocks") if depth__ > ::CrymbleUIHost::MAX_DEPTH
              r__.count.times { check_value(r__, {{T.type_vars[0]}}, depth__ + 1) }
            {% elsif T <= ::CrymbleUI::Widget %}
              op__ = r__.u16.to_i32
              if n__ = statement(op__)
                r__.refuse("a statement (#{n__}) where a widget is: it places none")
              end
              check_element(op__, r__, depth__)
            {% else %}
              ::CrymbleUIHost::Wire.check(r__, T)
            {% end %}
          {% end %}
        end

        def replay_value(r__ : ::CrymbleUIHost::Reader, t : T.class) forall T
          {% verbatim do %}
            {% if T.name(generic_args: false) == "Array" %}
              Array({{T.type_vars[0]}}).new(r__.count) { replay_value(r__, {{T.type_vars[0]}}) }
            {% elsif T <= ::CrymbleUI::Widget %}
              replay_element(r__.u16.to_i32, r__).not_nil! # the check refused a statement here
            {% else %}
              ::CrymbleUIHost::Wire.read(r__, T)
            {% end %}
          {% end %}
        end

        # The check pass of op `op`: reads past its arguments and block, refusing what does not decode
        def check_{{space.id}}(op : Int32, r__ : ::CrymbleUIHost::Reader, depth__ : Int32) : Nil
          case op
          {% for p in mine %}
            {% if p[6] == nil %}
              when {{p[1]}} then check_{{space.id}}_{{p[1]}}(r__, depth__)
            {% else %}
              when {{p[1]}} then r__.refuse({{space + " op " + p[1].stringify + " (" + p[8] + ") is not offered: " + p[6]}})
            {% end %}
          {% end %}
          else r__.refuse("no {{space.id}} op #{op} (the vocabulary has {{mine.size}})")
          end
        end

        {% if space == "element" %}
          # an element's widget; nil for a statement (in place in its block's list: it places none)
          def replay_element(op : Int32, r__ : ::CrymbleUIHost::Reader) : ::CrymbleUI::Widget?
        {% elsif space == "paint" %}
          def replay_paint(op : Int32, r__ : ::CrymbleUIHost::Reader) : Nil
        {% else %}
          def replay_call(op : Int32, r__ : ::CrymbleUIHost::Reader, w__ : ::CrymbleUIHost::Writer) : Nil
        {% end %}
          case op
          {% for p in mine %}
            {% if p[6] == nil %}
              when {{p[1]}} then replay_{{space.id}}_{{p[1]}}(r__{% if space == "call" %}, w__{% end %})
            {% end %}
          {% end %}
          else raise ::CrymbleUIHost::Refusal.new("no offered {{space.id}} op #{op}") # the check refused it already
          end
        end

        {% for p in mine %}
          {% if p[6] == nil %}
            {% m = p[2] %}
            {% params = p[3] %}
            {% bk = p[4] %}
            {% bslot = params.size %}
            # {{p[8].id}}
            private def check_{{space.id}}_{{p[1]}}(r__ : ::CrymbleUIHost::Reader, depth__ : Int32) : Nil
              {% if space == "element" && p[5] == "nil" %}
                check_statement({{p[8]}}, r__, depth__)
              {% end %}
              {% for q in params %}
                {% if q[2] %}
                  {% if q[1][0].starts_with?("cb(") %}r__.slot{% elsif q[1][0].starts_with?("fn(") %}check_function(r__){% elsif q[1][0].starts_with?("bind:") %}check_bound(r__, {{q[1][1].type_vars[0]}}){% else %}::CrymbleUIHost::Wire.check(r__, {{q[1][1]}}{% if q[1][2] %}?{% end %}){% end %}
                {% end %}
              {% end %}
              seen__ = 0_u64
              {% if space == "element" %}
                handle__ = false
              {% end %}
              while (s__ = r__.u8) != ::CrymbleUIHost::END_ARGS
                {% if space == "element" %}
                  if s__ == ::CrymbleUIHost::HANDLE
                    handle__ = true
                    next
                  end
                {% end %}
                seen__ |= 1_u64 << s__
                case s__
                {% for q, j in params %}
                  {% if !q[2] && !q[1][0].starts_with?("!") %}
                    when {{j}}
                      {% if q[1][0].starts_with?("cb(") %}
                        r__.slot
                      {% elsif q[1][0].starts_with?("opt:cb(") %}
                        r__.slot if r__.present?
                      {% elsif q[1][0].starts_with?("fn(") %}
                        check_function(r__)
                      {% elsif q[1][0].starts_with?("opt:fn(") %}
                        check_function(r__) if r__.present?
                      {% elsif q[1][0].starts_with?("bind:") %}
                        check_bound(r__, {{q[1][1].type_vars[0]}})
                      {% elsif q[1][0].starts_with?("opt:bind:") %}
                        check_bound(r__, {{q[1][1].type_vars[0]}}) if r__.present?
                      {% else %}
                        ::CrymbleUIHost::Wire.check(r__, {{q[1][1]}}{% if q[1][2] %}?{% end %})
                      {% end %}
                  {% end %}
                {% end %}
                {% if bk.starts_with?("cb(") %}
                  when {{bslot}} then r__.slot
                {% end %}
                else r__.refuse("{{p[8].id}} has no setter slot #{s__}{% if params.any? { |q| q[2] } %} (a required argument is no setter){% end %}")
                end
              end
              {% if bk.starts_with?("cb(") %}
                r__.refuse("{{p[8].id}}: its block (slot {{bslot}}) is required and not given") unless seen__.bit({{bslot}}) == 1
              {% elsif bk == "children" && p[0] == "compose" %}
                # a composite's own build: no statement inside it (GenApp#check_statement)
                composite_entered
                check_{{space.id}}_list(r__, depth__ + 1)
                composite_left
              {% elsif bk == "children" %}
                check_{{space.id}}_list(r__, depth__ + 1)
              {% elsif bk.starts_with?("ret:") %}
                {% if bk == "ret:el" %}check_unplaced({{p[8]}}, r__){% end %}
                check_value(r__, {{m.block_arg.restriction.output.resolve}}, depth__ + 1)
              {% end %}
              {% if space == "element" && p[5] == "nil" %}
                r__.refuse("a handle on a statement ({{p[8].id}}): it places no widget") if handle__
              {% elsif space == "element" %}
                check_handle({{p[1]}}, r__) if handle__ # after its block: handles count in the order elements close
              {% end %}
            end

            private def replay_{{space.id}}_{{p[1]}}(r__ : ::CrymbleUIHost::Reader{% if space == "call" %}, w__ : ::CrymbleUIHost::Writer{% end %})
              {% if bk.starts_with?("cb(") || params.any? { |q| q[1][0] =~ /^(opt:)?(cb|fn)\(/ } %}
                gen__ = replay_generation
              {% end %}
              {% for q in params %}
                {% a = q[0] %}
                {% if a == nil && q[1][0] == "timer" %}
                  # the app's own handle (Calls), taken out when this def ends the timer
                  self__ = answered_timer({{p[8]}}, r__.u32, ::CrymbleUIHost.ends_timer?({{p[7]}}, {{p[2].name.stringify}}))
                {% elsif a == nil %}
                  self__ = ::CrymbleUIHost::Wire.read(r__, {{q[1][1]}})
                {% elsif q[2] %}
                  {% if q[1][0].starts_with?("cb(") %}
                    raw_{{a.internal_name}} = action_proc(gen__, r__.u32, {{q[1][1]}})
                  {% elsif q[1][0].starts_with?("fn(") %}
                    raw_{{a.internal_name}} = function_proc(gen__, r__.u32, {{q[1][1]}})
                  {% elsif q[1][0].starts_with?("bind:") %}
                    # a binding's place: its Source is resolved once the element's arguments are read (its id among them)
                    bindp_{{a.internal_name}}__ = r__.u32
                  {% else %}
                    raw_{{a.internal_name}} = ::CrymbleUIHost::Wire.read(r__, {{q[1][1]}}{% if q[1][2] %}?{% end %})
                  {% end %}
                {% elsif !q[1][0].starts_with?("!") && q[1][0] != "userdata" %}
                  raw_{{a.internal_name}} = ::CrymbleUIHost::Unset.new.as(::CrymbleUIHost::Unset | {{a.restriction.resolve}})
                  {% if q[1][0].starts_with?("opt:bind:") %}
                    bindp_{{a.internal_name}}__ = nil.as(UInt32?)
                  {% end %}
                {% end %}
              {% end %}
              {% if bk.starts_with?("cb(") %}
                slot__ = 0_u32
              {% end %}
              {% if space == "element" %}
                handle__ = false
              {% end %}
              while (s__ = r__.u8) != ::CrymbleUIHost::END_ARGS
                {% if space == "element" %}
                  if s__ == ::CrymbleUIHost::HANDLE
                    handle__ = true
                    next
                  end
                {% end %}
                case s__
                {% for q, j in params %}
                  {% a = q[0] %}
                  {% if !q[2] && !q[1][0].starts_with?("!") && q[1][0] != "userdata" %}
                    when {{j}}
                      {% if q[1][0].starts_with?("cb(") %}
                        raw_{{a.internal_name}} = action_proc(gen__, r__.u32, {{q[1][1]}})
                      {% elsif q[1][0].starts_with?("opt:cb(") %}
                        raw_{{a.internal_name}} = r__.present? ? action_proc(gen__, r__.u32, {{q[1][1]}}) : nil
                      {% elsif q[1][0].starts_with?("fn(") %}
                        raw_{{a.internal_name}} = function_proc(gen__, r__.u32, {{q[1][1]}})
                      {% elsif q[1][0].starts_with?("opt:fn(") %}
                        raw_{{a.internal_name}} = r__.present? ? function_proc(gen__, r__.u32, {{q[1][1]}}) : nil
                      {% elsif q[1][0].starts_with?("bind:") %}
                        bindp_{{a.internal_name}}__ = r__.u32
                      {% elsif q[1][0].starts_with?("opt:bind:") %}
                        if r__.present?
                          bindp_{{a.internal_name}}__ = r__.u32
                        else
                          raw_{{a.internal_name}} = nil
                        end
                      {% else %}
                        raw_{{a.internal_name}} = ::CrymbleUIHost::Wire.read(r__, {{q[1][1]}}{% if q[1][2] %}?{% end %})
                      {% end %}
                  {% end %}
                {% end %}
                {% if bk.starts_with?("cb(") %}
                  when {{bslot}} then slot__ = r__.u32
                {% end %}
                end
              end
              # a binding's Source, by its place and the element's own id (host/docs/dump_format.md, "Bindings")
              {% idq = params.find { |q| q[0] != nil && q[0].name.stringify == "id" && q[1][0] == "opt:str" } %}
              {% for q in params %}
                {% a = q[0] %}
                {% if a != nil && (q[1][0].starts_with?("bind:") || q[1][0].starts_with?("opt:bind:")) %}
                  {% if idq && idq[2] %}
                    id__ = raw_{{idq[0].internal_name}}
                  {% elsif idq %}
                    id__ = (v__ = raw_{{idq[0].internal_name}}).is_a?(String) ? v__ : nil
                  {% else %}
                    id__ = nil
                  {% end %}
                  {% if q[2] %}
                    raw_{{a.internal_name}} = bound(bindp_{{a.internal_name}}__, {{q[1][1].type_vars[0]}}, id__)
                  {% else %}
                    if bp__ = bindp_{{a.internal_name}}__
                      raw_{{a.internal_name}} = bound(bp__, {{q[1][1].type_vars[0]}}, id__)
                    end
                  {% end %}
                {% end %}
              {% end %}
              # each argument under its own name, in order: a default naming an earlier parameter reads it
              {% for q in params %}
                {% a = q[0] %}
                {% if a != nil %}
                  {% if q[2] %}
                    {{a.internal_name}} = raw_{{a.internal_name}}
                  {% else %}
                    {% t = a.restriction.resolve %}
                    {% d = a.default_value %}
                    {% d = "#{t}.new(#{d})".id if d.is_a?(NumberLiteral) && !t.union? %}
                    {% if q[1][0].starts_with?("!") || q[1][0] == "userdata" %}
                      # no value crosses (user data: the check pass refused its slot): crymbleui's default
                      {{a.internal_name}} = {{d}}
                    {% else %}
                      {{a.internal_name}} = (v__ = raw_{{a.internal_name}}).is_a?(::CrymbleUIHost::Unset) ? ({{d}}) : v__
                    {% end %}
                  {% end %}
                {% end %}
              {% end %}
              {% args = params.reject { |q| q[0] == nil }.map { |q| "#{q[0].name}: #{q[0].internal_name}" }.join(", ") %}
              {% call = p[7] ? (p[7].stringify =~ /(\.class|:Module)$/ ? "#{p[7].stringify.gsub(/(\.class|:Module)$/, "").id}.#{m.name}" : "self__.#{m.name}") : m.name.stringify %}
              {% ins = bk.starts_with?("cb(") ? (m.block_arg.restriction.inputs || [] of ASTNode).map_with_index { |_x, k| "b#{k}__" }.join(", ") : "" %}
              {% if bk.starts_with?("cb(") && space == "element" && p[5] == "nil" %}
                # a statement's block is a HOOK: it fires as long as crymbleui keeps it, whichever build is live; the app
                # learns whose it is from what crymbleui did with it
                {% typed = (m.block_arg.restriction.inputs || [] of ASTNode).map_with_index { |x, k| "b#{k}__ : #{x.resolve}" }.join(", ") %}
                hook__ = ->({{typed.id}}) { fire_hook({{p[8]}}, slot__{% if ins != "" %}, {{ins.id}}{% end %}); nil }
                result__ = {{call.id}}({% if args != "" %}{{args.id}}, {% end %}&hook__)
                hook_placed(slot__, hook__)
              {% elsif bk.starts_with?("cb(") %}
                result__ = {{call.id}}({{args.id}}) { {% if ins != "" %}|{{ins.id}}| {% end %}fire_slot(gen__, slot__{% if ins != "" %}, {{ins.id}}{% end %}) }
              {% elsif bk == "children" %}
                result__ = {{call.id}}({{args.id}}) { replay_{{space.id}}_list(r__) }
              {% elsif bk.starts_with?("ret:") %}
                result__ = {{call.id}}({{args.id}}) { replay_value(r__, {{m.block_arg.restriction.output.resolve}}) }
              {% else %}
                result__ = {{call.id}}({{args.id}})
              {% end %}
              {% if space == "element" && p[5] == "nil" %}
                nil
              {% elsif space == "element" %}
                handle_made(result__) if handle__
                result__.as(::CrymbleUI::Widget)
              {% elsif space == "call" && p[5] == "timer" %}
                w__.u32(answer_timer(result__))
              {% elsif space == "call" && p[5] != "nil" %}
                ::CrymbleUIHost::Wire.write(w__, result__, {{kinds[m.return_type.resolve.stringify][1]}}{% if kinds[m.return_type.resolve.stringify][2] %}?{% end %})
              {% else %}
                nil
              {% end %}
            end
          {% end %}
        {% end %}
      end
    {% end %}
  end

  # A value as the dump writes it, a literal the foreign side reads: a number as Crystal prints it (Infinity,
  # -Infinity, NaN) or a bool (a string, a struct's, an enum's or bytes' text is no value there)
  def self.value_text(io : IO, v : Number | Bool) : Nil
    io << v
  end

  # FNV-1a 64
  def self.hash_of(text : String) : UInt64
    h = 0xcbf29ce484222325_u64
    text.each_byte { |b| h = (h ^ b) &* 0x100000001b3_u64 }
    h
  end
end

module CrymbleUIHost
  derive([::CrymbleUI::DSL::BuilderMethods, ::CrymbleUIHost::Builders], [::CrymbleUIHost::Composites], [::CrymbleUI::PrimitiveBuilder],
    [::CrymbleUIHost::Queries, ::CrymbleUIHost::Global::Theme], [::CrymbleUIHost::Commands], [::CrymbleUIHost::Foreign])

  # The owners' restrictions and defaults resolve here, where CrymbleUI is included: a name of this namespace that
  # crymbleui has too would shadow crymbleui's in them
  macro finished
    {% for c in @type.constants %}
      {% raise "CrymbleUIHost::#{c} shadows CrymbleUI::#{c} in the derived signatures: rename it" if ::CrymbleUI.has_constant?(c) %}
    {% end %}
  end
end
