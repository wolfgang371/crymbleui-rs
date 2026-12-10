# The todo app of rust/ports/src/todo.rs (the README's example, its gauge a custom widget: custom.cr), twice: as
# Crystal writes it with crymbleui's DSL, and as the foreign side writes it - the same tree, encoded with Enc::Ui as
# the Rust builder does (its gauge's data as Rust writes it; spec/support/answers.cr answers its measure and paint).
# `Large` is a tree of 2,000 widgets, likewise twice.
require "./custom"

module Twins
  record Item, key : String, title : String, done : Bool

  class TodoState
    property count = 0
    property show_done = false
    property name = ""
    property level = 0.25
    property gauge_size = 1.0
    getter clicks = [] of Float64
    property items : Array(Item) = ("a".."f").map_with_index { |k, i| Item.new(k, "Item #{k.upcase}", i % 3 == 1) }
  end

  class Todo < CrymbleUI::App
    getter s = TodoState.new

    def build : CrymbleUI::Widget
      window("Todo", 420, 400) do
        vstack(id: "main", spacing: 6) do
          text("Count: #{s.count}", id: "count")
          hstack do
            button("Inc", id: "inc") { s.count += 1; request_rebuild }
            checkbox("Show done", checked: s.show_done, id: "show_done") { s.show_done = !s.show_done; request_rebuild }
          end
          text_input(value: s.name, id: "name", placeholder: "Name") { |v| s.name = v; request_rebuild }
          text(s.name.empty? ? "Hello, nobody" : "Hello, #{s.name}", id: "hello")
          scroll_view(id: "list", max_height: 90) do
            vstack(spacing: 2) do
              s.items.each do |item|
                next unless s.show_done || !item.done
                hstack(id: "row_#{item.key}") do
                  text(item.title)
                  button("x", id: "del_#{item.key}") { s.items = s.items.reject(&.key.== item.key); request_rebuild }
                end
              end
            end
          end
          level = s.level
          widget(Gauge.new(value: s.level, size: s.gauge_size, id: "g") { s.clicks << level; request_rebuild })
        end
      end
    end
  end

  # The same build, written as the foreign side writes it
  def self.todo_build(ui : Enc::Ui, s : TodoState) : Nil
    ui.el("window", {"title" => "Todo", "width" => 420, "height" => 400} of String => Enc::V) do
      ui.el("vstack", {"id" => "main", "spacing" => 6.0} of String => Enc::V) do
        ui.el("text", {"content" => "Count: #{s.count}", "id" => "count"} of String => Enc::V)
        ui.el("hstack") do
          ui.el("button", {"label" => "Inc", "id" => "inc"} of String => Enc::V, action: ui.handler { s.count += 1 })
          ui.el("checkbox", {"label" => "Show done", "checked" => s.show_done, "id" => "show_done"} of String => Enc::V,
            action: ui.handler { s.show_done = !s.show_done })
        end
        ui.el("text_input", {"value" => s.name, "id" => "name", "placeholder" => "Name"} of String => Enc::V,
          action: ui.handler { |r| s.name = r.str })
        ui.el("text", {"content" => s.name.empty? ? "Hello, nobody" : "Hello, #{s.name}", "id" => "hello"} of String => Enc::V)
        ui.el("scroll_view", {"id" => "list", "max_height" => 90.0} of String => Enc::V) do
          ui.el("vstack", {"spacing" => 2.0} of String => Enc::V) do
            s.items.each do |item|
              next unless s.show_done || !item.done
              key = item.key
              ui.el("hstack", {"id" => "row_#{key}"} of String => Enc::V) do
                ui.el("text", {"content" => item.title} of String => Enc::V)
                ui.el("button", {"label" => "x", "id" => "del_#{key}"} of String => Enc::V,
                  action: ui.handler { s.items = s.items.reject(&.key.== key) })
              end
            end
          end
        end
        level = s.level
        ui.el("custom", {"widget" => Answers.gauge(s.level, s.gauge_size), "id" => "g"} of String => Enc::V,
          action: ui.handler { s.clicks << level })
      end
    end
  end

  def self.todo_app : {CrymbleUIHost::GenApp, Enc::Foreign(TodoState)}
    f = Enc::Foreign(TodoState).new(TodoState.new) { |ui, s| todo_build(ui, s) }
    {CrymbleUIHost::GenApp.new(f), f}
  end

  ROWS = 400 # 5 widgets a row: hstack, two texts, a button, a checkbox

  class LargeState
    property titles : Array(String) = (0...ROWS).map { |i| "Row #{i}" }
    property done : Array(Bool) = (0...ROWS).map { |i| i % 3 == 0 }
  end

  class Large < CrymbleUI::App
    getter s = LargeState.new

    def build : CrymbleUI::Widget
      window("Large", 800, 600) do
        scroll_view(id: "list") do
          vstack(id: "main", spacing: 2.0) do
            ROWS.times do |i|
              hstack(id: "row_#{i}") do
                text(s.titles[i])
                text("##{i}", font_scale: -1)
                button("x", id: "del_#{i}") { request_rebuild }
                checkbox("done", checked: s.done[i]) { request_rebuild }
              end
            end
          end
        end
      end
    end
  end

  def self.large_build(ui : Enc::Ui, s : LargeState) : Nil
    ui.el("window", {"title" => "Large", "width" => 800, "height" => 600} of String => Enc::V) do
      ui.el("scroll_view", {"id" => "list"} of String => Enc::V) do
        ui.el("vstack", {"id" => "main", "spacing" => 2.0} of String => Enc::V) do
          ROWS.times do |i|
            ui.el("hstack", {"id" => "row_#{i}"} of String => Enc::V) do
              ui.el("text", {"content" => s.titles[i]} of String => Enc::V)
              ui.el("text", {"content" => "##{i}", "font_scale" => -1} of String => Enc::V)
              ui.el("button", {"label" => "x", "id" => "del_#{i}"} of String => Enc::V, action: ui.handler { })
              ui.el("checkbox", {"label" => "done", "checked" => s.done[i]} of String => Enc::V, action: ui.handler { })
            end
          end
        end
      end
    end
  end

  def self.large_app : {CrymbleUIHost::GenApp, Enc::Foreign(LargeState)}
    f = Enc::Foreign(LargeState).new(LargeState.new) { |ui, s| large_build(ui, s) }
    {CrymbleUIHost::GenApp.new(f), f}
  end
end
