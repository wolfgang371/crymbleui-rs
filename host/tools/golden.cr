# THE GOLDENS of one port of the sweep: its ORIGINAL - a crymbleui app, unchanged - played by the port's steps file in
# a Session (as the testing API plays the Rust port), and per `snap` the window's pixels (`<n>.rgba`, RGBA rows) and
# the text drawn since the snap before (`<n>.text`, as the boundary's text-log query answers it) and the images drawn
# since the snap before (`<n>.images`: each one's identity, rect and tint, as the image-log query answers it - headless
# no image pixel is drawn, so this is what tells two images apart) and the widget tree
# (`<n>.tree`: the window's size and title, the quits asked, ` not resizable` when asked, every path id in tree order, as the tree query answers
# it) and the builds the app made so far (`<n>.builds`: the session's count, which the sweep prints beside the port's), written into the out directory beside the steps file and the original as they were played (`steps`,
# `original`: the Rust half compares them with the current files, so a golden older than either is stale) and the
# steps as this tool read them (`acts`: the Rust half plays THAT file, so the language has one reader), and what the
# original printed (`stdout`: the whole play's; the tool's own lines go to stderr). The Makefile adds `library`, the
# stamp of the library they were made beside, and `done`.
#
# The Makefile compiles it per port from a wrapper of two lines - `require` this file, then the original - so the
# original's own `CrymbleUI.run(app)` lands in the `run` below: the last definition wins. An original that does not
# run itself (a twin in spec/twins/) gets a third line, `CrymbleUI.run(<its App class>.new)`. One program per original:
# the originals' class names collide (two `HelloWorld`s), and two in one program would merge into one class.
#
#   golden <steps file> <out dir> <original>   (run from host/: the original's path is relative to it; <original> is
#                                              the first step's argument as the Makefile read it, checked here; the
#                                              play itself runs in crymbleui's checkout, as crymbleui runs its apps)
#
# THE STEPS LANGUAGE, read here only. One step a line; a blank line or one starting with `#` (a comment: what the next
# steps are for) is skipped. The first step names the original:
#
#   original <path> [<App class>]   the app, a path from host/ (`lib/crymble-ui/tutorials/tutorial-05.cr`)
#   click <target> [<x> <y>]        the real mouse path at the target's centre, or at the point x, y (numbers) from its
#                                   top left corner (a cell's checkbox in a matrix, as a user clicks it); refused when
#                                   the point lies outside the target or shows another widget
#   type <target> <text>            click the target, then type the rest of the line; a text in double quotes is
#                                   typed as written between them, its spaces too (`type text_input " "`)
#   wheel <target> <notches>        the wheel over the target's centre, positive away from the user
#   hover <target>                  the pointer moved onto the target's centre (the real hover path: the app's
#                                   `on_hover_change` runs; also while a drag is held); refused when it shows
#                                   another widget, or in a matrix
#   press <chord>                   a key or chord to what holds the keyboard (`Enter`, `Ctrl+A`)
#   advance <seconds>               crymbleui's clock (held otherwise) moves on, 0 to 3600 seconds; timers due run
#   snap                            the screen is compared here: tree, pixels and the text drawn since the last snap
#   covered <target>                no act reaches the target: a click on it is refused because its centre shows
#                                   another widget (an overlay lies on it, in the original too); the refusal is the
#                                   step's argument in `acts`, and the port's click must be refused with the same words.
#                                   A target whose click lands is refused here (use `click`), and one whose centre shows
#                                   nothing (out of view: bring it in with `wheel`)
#   drag <source> <target>          the draggable at or above the source dropped on the drop target at or above the
#                                   target (at its centre, as the testing Driver drags); a refused drop refuses it
#   drag <source> <target> refused  the drop target refuses the drag (a type it does not accept): the refusal is the
#                                   step's argument in `acts` after the target, and the port's drop must be refused
#                                   with the same words. A drop that lands is refused here (leave out `refused`)
#   hold <source> <target>          a drag held: the press at the draggable at or above the source (its centre, the
#                                   real mouse path) and the mouse moved to the target's centre (any widget); the drag is
#                                   in progress (its ghost drawn: a `snap` shows it) until `release`
#   release                         the held drag let go where the mouse is: a drop target there that accepts it takes
#                                   it, else nothing is dropped
#   close [<target>]                without a target the window's close button (crymbleui's close request: the
#                                   app's `on_closed`, else it quits); with one the close button of the window panel
#                                   it names (crymbleui's testing Driver presses it; the panel needs an id)
#
# A steps file without a `snap` is refused (it would compare nothing).
#
# A target is one token as the testing API takes it: a widget's path-id segment (its id, else its label, else its
# class), `#n` for the n-th in tree order, a key with a space or one ending in `#<digits>` in double quotes
# (`click "+ Increment"`, `click checkbox#2`, `click "Item #3"#1`); it holds no tab. A number is `-?digits[.digits]`
# (ASCII digits). The whole script
# is read before any step runs; a malformed line is refused naming it, and a step the app refuses (a target that does
# not resolve, a click whose centre shows another widget) ends the play: `refused` holds `line <n>: <message>`, the
# snaps before it stay, and the tool still exits 0 so that `make golden` goes on to the next port (the sweep reports
# the port as one that could not run).
#
# `acts`: one step a line, `<line>\t<verb>\t<target>\t<argument>` (the argument last: a typed text may hold a tab; a
# `covered` step's is the original's refusal, empty when the play ended before the step), written once the play has
# ended. A drag's (and a hold's) argument is its target; a refused drag is the verb `drag-refused`, its argument the target, a tab and
# the original's refusal (none when the play ended before the step).
require "file_utils"
require "../src/crymbleui_host/session"

module CrymbleUIHost::Golden
  # One step of a steps file: its line number, its verb, its target ("" for none) and its argument ("" for none)
  record Step, line : Int32, verb : String, target : String, arg : String

  NUMBER  = /\A-?[0-9]+(\.[0-9]+)?\z/
  # crymbleui's checkout, from host/ (where the tool runs: the Makefile's CRYMBLEUI)
  CRYMBLEUI_CHECKOUT = "lib/crymble-ui"
  SECONDS = 3600

  # Every step of a steps file, checked before any runs; the first names the original
  def self.read(text : String) : Array(Step)
    steps = [] of Step
    text.each_line.with_index(1) do |raw, n|
      line = raw.strip
      next if line.empty? || line.starts_with?('#')
      verb, _, rest = line.partition(' ')
      target, rest = verb.in?("click", "type", "wheel", "hover", "covered", "drag", "hold", "close") ? split_target(rest.lstrip, n) : {"", rest.lstrip}
      onto, tail = verb.in?("drag", "hold") ? split_target(rest, n) : {"", ""}
      rest = rest[1...-1] if verb == "type" && rest.size >= 2 && rest.starts_with?('"') && rest.ends_with?('"')
      why = case verb
            when "original" then !steps.empty? ? "comes first, once" : rest.empty? ? "needs a path" : nil
            when "click"    then "takes a target, then nothing or x and y, two numbers" unless rest.empty? || point?(rest)
            when "covered"  then "takes a target only" unless rest.empty?
            when "hover"    then "takes a target only" unless rest.empty?
            when "type"     then "needs a text after the target" if rest.empty?
            when "wheel"    then "needs notches, a number" unless rest.matches?(NUMBER)
            when "press"    then "needs a key" if rest.empty?
            when "advance"  then "needs seconds, 0 to #{SECONDS}" unless rest.matches?(NUMBER) && !rest.starts_with?('-') && rest.to_f <= SECONDS
            when "snap"     then "takes nothing" unless rest.empty?
            when "drag"     then onto.empty? ? "needs a target to drop on" : (tail.in?("", "refused") ? nil : "takes two targets, then `refused` or nothing")
            when "close"    then "takes a target or nothing" unless rest.empty?
            when "hold"     then onto.empty? ? "needs a target to hold the drag over" : (tail.empty? ? nil : "takes two targets")
            when "release"  then "takes nothing" unless rest.empty?
            else                 raise Refusal.new("line #{n}: no step #{verb.inspect}")
            end
      why = "needs a target" if why.nil? && target.empty? && verb.in?("click", "type", "wheel", "hover", "covered", "drag", "hold")
      why = "has a tab in its target" if why.nil? && (target.includes?('\t') || onto.includes?('\t'))
      raise Refusal.new("line #{n}: #{verb} #{why}") if why
      raise Refusal.new("line #{n}: the first step is `original <path>`") if steps.empty? && verb != "original"
      steps << case verb
      when "drag" then Step.new(n, tail.empty? ? "drag" : "drag-refused", target, onto)
      when "hold" then Step.new(n, verb, target, onto)
      when "click" then Step.new(n, verb, target, rest.split(' ', remove_empty: true).join(' '))
      else             Step.new(n, verb, target, rest)
      end
    end
    raise Refusal.new("no steps: the first step is `original <path>`") if steps.empty?
    raise Refusal.new("no snap: the screen is compared only at a `snap`") unless steps.any? { |s| s.verb == "snap" }
    steps
  end

  # Whether `rest` is two numbers, a click's point
  def self.point?(rest : String) : Bool
    parts = rest.split(' ', remove_empty: true)
    parts.size == 2 && parts.all?(&.matches?(NUMBER))
  end

  # The target token at the start of `rest` (quoted: to the closing quote, then `#n` if one follows) and what follows
  def self.split_target(rest : String, n : Int32) : {String, String}
    if rest.starts_with?('"')
      close = (rest.index('"', 1) || raise Refusal.new("line #{n}: the target's quote does not close")) + 1
      close += $~[0].size if rest[close..].match(/\A#\d+/)
    else
      close = rest.index(' ') || rest.size
    end
    {rest[0...close], rest[close..].lstrip}
  end

  # Play `steps` on `app` into `dir`; a refused step is written to `refused` and ends the play. The refusal of each
  # `covered` and refused `drag` step played goes into `answers` (its argument in `acts`), by its line
  def self.play(app : CrymbleUI::App, steps : Array(Step), dir : String, answers : Hash(Int32, String)) : Nil
    s = Session.new(app)
    snaps = 0
    steps.each do |step|
      case step.verb
      when "snap"
        snaps += 1
        File.write("#{dir}/#{snaps}.rgba", s.pixels)
        File.write("#{dir}/#{snaps}.text", Session.encode_log(s.text_log))
        File.write("#{dir}/#{snaps}.images", Session.encode_images(s.image_log))
        File.write("#{dir}/#{snaps}.tree", s.tree)
        File.write("#{dir}/#{snaps}.builds", s.builds.to_s)
      when "click"   then s.act(1, step.target, step.arg.empty? ? Bytes.empty : step.arg.split(' ', remove_empty: true).map { |v| Session.f64_bytes(v.to_f) }.reduce { |a, b| a + b })
      when "type"    then s.act(2, step.target, step.arg.to_slice)
      when "wheel"   then s.act(3, step.target, Session.f64_bytes(step.arg.to_f))
      when "press"   then s.act(4, "", step.arg.to_slice)
      when "advance" then s.act(5, "", Session.f64_bytes(step.arg.to_f))
      when "covered" then answers[step.line] = cover(s, step.target)
      when "drag"    then s.act(7, step.target, step.arg.to_slice)
      when "hold"    then s.act(13, step.target, step.arg.to_slice)
      when "release" then s.act(14, "", Bytes.empty)
      when "hover"   then s.act(15, step.target, Bytes.empty)
      when "close"   then step.target.empty? ? s.act(11, "", Bytes.empty) : s.act(12, step.target, Bytes.empty)
      when "drag-refused" then answers[step.line] = "#{step.arg}\t#{undropped(s, step)}"
      end
    rescue ex
      return refuse(dir, "line #{step.line}: #{ex.message}")
    end
    STDERR.puts "#{dir}: #{snaps} snaps"
  ensure
    s.try(&.close)
  end

  # A `covered` step: the refusal of a click on `target` because its centre shows another widget; any other refusal
  # (no such widget), a centre that shows nothing (out of view: a user brings it in by `wheel`), or a click that
  # lands, refuses the step. Told apart by the words of Target#click's refusal: a refusal class of its own would be
  # exact, and is not worth it for one caller
  def self.cover(s : Session, target : String) : String
    begin
      s.act(1, target, Bytes.empty)
    rescue ex : Refusal
      m = ex.message.to_s
      raise ex unless m.includes?(": its centre ")
      unless m.includes?(" shows \"")
        raise Refusal.new("covered #{target}: #{m}: no widget covers it (out of view: bring it in with `wheel`)")
      end
      return m
    end
    raise Refusal.new("covered #{target}: its click landed, so it is not covered (use `click`)")
  end

  # A refused `drag` step: the drop target's refusal of the drop; any other refusal (no such widget, no draggable or
  # drop target there), or a drop that lands, refuses the step
  def self.undropped(s : Session, step : Step) : String
    begin
      s.act(7, step.target, step.arg.to_slice)
    rescue ex : Refusal
      raise ex unless ex.message.to_s.includes?(": the drop was refused: ")
      return ex.message.to_s
    end
    raise Refusal.new("drag #{step.target} #{step.arg} refused: the drop landed (leave out `refused`)")
  end

  def self.refuse(dir : String, message : String) : Nil
    File.write("#{dir}/refused", message)
    STDERR.puts "#{dir}: REFUSED #{message}"
  end

  # The original's `CrymbleUI.run(app)`, as the tool runs it: the steps file and the out directory from the command line
  def self.main(app : CrymbleUI::App, steps_file : String, dir : String, made : String) : Nil
    dir = File.expand_path(dir) # the play runs in crymbleui's checkout
    FileUtils.rm_rf(dir)
    Dir.mkdir_p(dir)
    STDOUT.reopen(File.new("#{dir}/stdout", "w")) # what the original prints, compared with what the port prints
    text = File.read(steps_file)
    File.write("#{dir}/steps", text)
    steps = read(text)
    if steps.first.arg.split != made.split # the words the Makefile uses: the path, the class
      raise Refusal.new("the Makefile read the original as #{made.inspect}, the steps file names #{steps.first.arg.inspect}")
    end
    File.write("#{dir}/original", File.read(steps.first.arg.split(' ').first))
    answers = {} of Int32 => String
    begin
      # in crymbleui's checkout, as crymbleui runs its apps (`./bin/tutorial-25` there): what an original reads from
      # its working directory at run time is crymbleui's (tutorial-25's `shards version`)
      Dir.cd(CRYMBLEUI_CHECKOUT) { play(app, steps, dir, answers) }
    ensure
      File.write("#{dir}/acts", String.build { |io| steps.each { |st| io << st.line << '\t' << st.verb << '\t' << st.target << '\t' << answers.fetch(st.line, st.arg) << '\n' } })
    end
  rescue ex
    refuse(dir, ex.message.to_s)
  ensure
    STDOUT.flush
  end
end

struct Time
  # The original's local wall time is the session's (Session.local_now: a held epoch that only `advance` moves), as the
  # port's `local_time` is - so a clock prints the same digits in both and in any zone. Process-wide: this program runs
  # one original. Before the session holds the clock (an original that reads the time when it is made) the epoch itself
  def self.local(location : Location = Location.local) : Time
    (CrymbleUIHost::Session.local_now || CrymbleUIHost::Session.local_epoch).in(location)
  end
end

module CrymbleUI
  # The sweep's run (the original's call lands here): its steps file plays the app headless on crymbleui's GUI thread,
  # as the boundary plays a Rust port, instead of opening a window
  def self.run(app : App)
    steps_file, dir, made = ARGV
    on_gui_thread { CrymbleUIHost::Golden.main(app, steps_file, dir, made) }
  end
end
