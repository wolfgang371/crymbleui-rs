require "./owners"

# THE TARGET of an act: one string naming one widget as crymbleui names it - its own path-id segment (`Widget#path_id`
# minus its parent's: its id, else its label, else its class), then `#n` for the n-th widget with that segment in tree
# order (the window tree, then its overlays, where the testing Driver looks). A bare key that several widgets share is
# refused, naming the ordinals; a key that itself ends in `#<digits>` is written in double quotes ("Item #3"#2). The
# acts are crymbleui's public testing API, so a target acts as a user's input does.
module CrymbleUIHost
  class Target
    include CrymbleUI::Testing::GUITestHelpers

    getter key : String
    # 1-based; nil: the key must name exactly one widget
    getter nth : Int32?

    def initialize(@key : String, @nth : Int32?)
    end

    # The target a string names; a malformed one is refused
    def self.parse(text : String) : Target
      if text.starts_with?('"')
        close = text.index('"', 1) || raise Refusal.new("target #{text}: the quote does not close")
        key = text[1...close]
        rest = text[close + 1..]
      elsif m = text.match(/\A(.*)#(\d+)\z/m)
        key, rest = m[1], "##{m[2]}"
      else
        key, rest = text, ""
      end
      raise Refusal.new("target #{text.inspect}: no key") if key.empty?
      return new(key, nil) if rest.empty?
      n = rest.lchop?('#').try(&.to_i?) || raise Refusal.new("target #{text}: after the key comes #n or nothing")
      raise Refusal.new("target #{text}: ordinals count from 1") if n < 1
      new(key, n)
    end

    # The segment of `w` in its path id, as crymbleui makes it: `Widget#path_id` minus its parent's (exact for a label
    # that holds a slash: the parent's path id is a prefix of the child's)
    def self.segment(w : CrymbleUI::Widget) : String
      (p = w.parent) ? w.path_id.lchop("#{p.path_id}/") : w.path_id
    end

    def to_s(io : IO) : Nil
      plain = !@key.matches?(/#\d+\z/) && !@key.starts_with?('"')
      plain ? (io << @key) : @key.inspect(io)
      io << '#' << @nth if @nth
    end

    # Where a target is looked for: the window tree, then the window's overlays - where the testing Driver looks. They
    # are restated here because the Driver's own (`Driver#roots`, `Driver#all`) are private, and making them public would
    # change crymbleui for this host alone
    def self.roots(app : CrymbleUI::App) : Array(CrymbleUI::Widget)
      root = app.root || raise Refusal.new("the app has no root widget")
      [root] + (root.as?(CrymbleUI::Window).try(&.overlays) || [] of CrymbleUI::Widget)
    end

    # The one widget this target names in `app`, or a Refusal saying why not
    def resolve(app : CrymbleUI::App) : CrymbleUI::Widget
      key = @key
      found = Target.roots(app).flat_map { |r| r.find_all { |w| Target.segment(w) == key } }
      if n = @nth
        return found[n - 1] if n <= found.size
        raise Refusal.new("#{self}: #{found.size} widget#{found.size == 1 ? " is" : "s are"} #{@key.inspect}")
      end
      return found.first if found.size == 1
      raise Refusal.new("#{self}: no widget is #{@key.inspect}; #{Target.near(app, key)}") if found.empty?
      raise Refusal.new("#{self}: #{found.size} widgets are #{@key.inspect}; name one as #{Target.new(@key, 1)}..##{found.size}")
    end

    # What exists near a key that names no widget, by target: the widgets that show it as their text or whose segment
    # holds it (in any case), else every target there is (the first 12, in tree order)
    def self.near(app : CrymbleUI::App, key : String) : String
      all = roots(app).flat_map(&.find_all { true })
      segments = all.map { |w| segment(w) }
      shared = segments.tally
      nth = Hash(String, Int32).new(0)
      targets = segments.map { |s| new(s, shared[s] > 1 ? (nth[s] += 1) : nil).to_s }
      k = key.downcase
      near = all.each_with_index.compact_map do |(w, i)|
        shows = Target.shows(w)
        if shows && shows.downcase.includes?(k)
          shows == segments[i] ? targets[i] : "#{targets[i]} (shows #{shows.inspect})"
        elsif segments[i].downcase.includes?(k)
          targets[i]
        end
      end.to_a.uniq
      return "near it: #{near.first(12).join(", ")}" unless near.empty?
      each = segments.uniq.map { |s| shared[s] > 1 ? "#{new(s, 1)}..##{shared[s]}" : new(s, nil).to_s }
      "there are #{each.first(12).join(", ")}#{each.size > 12 ? " and #{each.size - 12} more" : ""}"
    end

    # The text a widget shows as its own, as the testing Driver reads it (`Driver#text`: its private `text_of`, restated
    # for the widgets that show one string of their own; nil for the others)
    def self.shows(w : CrymbleUI::Widget) : String?
      case w
      when CrymbleUI::Text, CrymbleUI::Button, CrymbleUI::Checkbox then w.text
      when CrymbleUI::TextInput                                    then w.value
      end
    end

    # The acts take what settles the app they act on: a Session (headless, or in a real window) or a testing Driver

    # A click as a user's: the clock past the double-click time (as Driver#click), the real mouse path at the
    # target's centre - or, given `offset`, at that point from the target's top left corner (a place inside it: a cell
    # of a matrix, a panel's title bar) -, settled. Refused when the point lies outside the target or hits another
    # widget (out of view, covered): the press would land there
    def click(d : Session | CrymbleUI::Testing::Driver, offset : CrymbleUI::Vec2? = nil) : Nil
      w = resolve(d.app)
      b = w.viewport_bounds
      at = offset ? CrymbleUI::Vec2.new(b.x + offset.x, b.y + offset.y) : b.center
      where = offset ? "its point #{offset.x.round(1)},#{offset.y.round(1)}" : "its centre"
      if offset && !(0 <= offset.x < b.width && 0 <= offset.y < b.height)
        raise Refusal.new("#{self}: #{where} lies outside it (#{b.width.round(1)} x #{b.height.round(1)})")
      end
      hit = d.app.widget_at(at)
      unless hit && (hit.same?(w) || hit.find_ancestor(&.same?(w)))
        raise Refusal.new("#{self}: #{where} #{at.x.round(1)},#{at.y.round(1)} shows #{hit ? Target.segment(hit).inspect : "nothing"}" +
                          (hit ? " (#{hit.path_id})" : ""))
      end
      CrymbleUI::Clock.advance(CrymbleUI::Testing::Driver::DOUBLE_CLICK_STEP)
      click_at(d.app, at)
      d.settle
    end

    # The pointer moved onto the target's centre, as a user's move reports it (crymbleui's testing `Driver#hover`, which
    # finds its target by id, made here of the same public parts): the hover derived there through the app's real path
    # (App#update_hover: the hovered widget, its enter and exit, the app's `on_hover_change`), settled - also while a
    # drag is held (act 13), as the Driver hovers, where a user's move then goes to the pressed widget. Refused when the
    # target lies in a VirtualMatrix (the grid takes the hover, as the Driver refuses it) and when its centre shows
    # another widget (out of view, covered)
    def hover(d : Session | CrymbleUI::Testing::Driver) : Nil
      w = resolve(d.app)
      w.each_ancestor(self_too: true) do |a|
        raise Refusal.new("hover #{self}: goes through a VirtualMatrix, which acts on the cell under the mouse") if a.is_a?(CrymbleUI::VirtualMatrix)
      end
      at = w.viewport_bounds.center
      hit = d.app.widget_at(at)
      unless hit && (hit.same?(w) || hit.find_ancestor(&.same?(w)))
        raise Refusal.new("hover #{self}: its centre #{at.x.round(1)},#{at.y.round(1)} shows #{hit ? Target.segment(hit).inspect : "nothing"}" +
                          (hit ? " (#{hit.path_id})" : ""))
      end
      d.app.update_hover(at)
      d.settle
    end

    # Click the target, then type `text` to what holds the keyboard
    def type(d : Session | CrymbleUI::Testing::Driver, text : String) : Nil
      click(d)
      d.type(text)
    end

    # A drag as a user's, as crymbleui's testing Driver plays one (`Driver#drag`; it finds its ends by id, a target by
    # its path-id segment, so the act is made here of the same public parts): the draggable at or above this target
    # onto the drop target at or above `onto`. Refused when either end lies in a VirtualMatrix (a matrix acts on the cell
    # under the mouse) or the draggable does not act (disabled, not shown: it drags nothing). Then the press, at the
    # draggable's centre, as App#handle_mouse_down makes it: the popups it is outside of close, the draggable takes the
    # focus a press gives, the menus it is outside of close (a press that closed the menu it landed on does nothing
    # more), its panel comes to the front; the drop lands at the drop target's centre; settled. Refused with crymbleui's
    # reason when the drop target refuses the drag: the gesture has run then, and nothing was dropped
    def drag(d : Session | CrymbleUI::Testing::Driver, onto : Target) : Nil
      app = d.app
      source = at_or_above(resolve(app), "draggable") { |w| w.is_a?(CrymbleUI::Draggable) }
      target = onto.at_or_above(onto.resolve(app), "drop target") { |w| w.is_a?(CrymbleUI::DropTarget) }
      {source, target}.each do |w|
        w.each_ancestor(self_too: true) do |a|
          raise Refusal.new("drag #{self} onto #{onto} goes through a VirtualMatrix, which acts on the cell under the mouse") if a.is_a?(CrymbleUI::VirtualMatrix)
        end
      end
      unless source.acts?
        raise Refusal.new("drag #{self} onto #{onto}: the draggable #{Target.segment(source).inspect} #{source.chain_enabled? ? "is not shown" : "is disabled"}")
      end
      app.dismiss_popups(source.viewport_bounds.center)
      app.focus_on_press(source)
      unless app.dismiss_menus(source)
        source.bring_containing_panel_to_front
        reason = app.drag_manager.drag_onto(source, target, target.viewport_bounds.center)
      end
      d.settle
      raise Refusal.new("drag #{self} onto #{onto}: the drop was refused: #{reason}") if reason
    end

    # A drag held as a user's: the press at the centre of the draggable at or above this target (the real mouse path,
    # App#handle_mouse_down; refused when that centre shows another widget) and the mouse moved to the centre of `over`
    # (any widget, a drop target or not), settled: the drag in progress until the release. Refused as a drag is when
    # either end lies in a VirtualMatrix or the draggable does not act. Answers where the mouse is
    def hold(d : Session | CrymbleUI::Testing::Driver, over : Target) : CrymbleUI::Vec2
      app = d.app
      source = at_or_above(resolve(app), "draggable") { |w| w.is_a?(CrymbleUI::Draggable) }
      to = over.resolve(app)
      {source, to}.each do |w|
        w.each_ancestor(self_too: true) do |a|
          raise Refusal.new("hold #{self} over #{over} goes through a VirtualMatrix, which acts on the cell under the mouse") if a.is_a?(CrymbleUI::VirtualMatrix)
        end
      end
      unless source.acts?
        raise Refusal.new("hold #{self} over #{over}: the draggable #{Target.segment(source).inspect} #{source.chain_enabled? ? "is not shown" : "is disabled"}")
      end
      from = source.viewport_bounds.center
      hit = app.widget_at(from)
      unless hit && (hit.same?(source) || hit.find_ancestor(&.same?(source)))
        raise Refusal.new("hold #{self}: the draggable's centre #{from.x.round(1)},#{from.y.round(1)} shows #{hit ? Target.segment(hit).inspect : "nothing"}")
      end
      at = to.viewport_bounds.center
      app.handle_mouse_down(from)
      app.handle_mouse_move(at)
      d.settle
      at
    end

    # The widget or its nearest ancestor that `match` takes, or a Refusal naming what is missing
    protected def at_or_above(w : CrymbleUI::Widget, what : String, & : CrymbleUI::Widget -> Bool) : CrymbleUI::Widget
      x = w
      while x
        return x if yield x
        x = x.parent
      end
      raise Refusal.new("#{self}: no #{what} at or above #{w.path_id.inspect}")
    end

    # The mouse wheel over the target's centre, `notches` positive away from the user (`shift`: held, the wheel scrolls
    # sideways, as crymbleui hands a Shift wheel on), settled
    def wheel(d : Session | CrymbleUI::Testing::Driver, notches : Float64, shift = false) : Nil
      d.app.handle_mouse_wheel(CrymbleUI::Vec2.new(0.0, notches), resolve(d.app).viewport_bounds.center, shift)
      d.settle
    end
  end
end
