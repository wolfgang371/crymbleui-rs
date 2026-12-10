require "spec"
require "../src/crymbleui_host/host"
require "./support/encoder"
require "./support/arms"

include CrymbleUI::Testing::GUITestHelpers

# Headless crymbleui, as its own specs set it up
CrymbleUI::Widget.font = CrymbleUI::Testing::TestFont.new
CrymbleUI::Widget.scheduler = CrymbleUI::Scheduler.new
CrymbleUI::Widget.focus_manager = CrymbleUI::FocusManager.new

Spec.before_each { CrymbleUI::Widget.focus_manager.clear_focus }
require "crymble-ui/testing/app_release_spec_hooks"
Spec.before_each do
  CrymbleUI::FontSizing.reset_zoom
  CrymbleUI::Theme.set(:light)
  CrymbleUI::Widget.clipboard = CrymbleUI::Testing::TestClipboard.new
  CrymbleUI::Layer.clear_registry
  CrymbleUI::WindowPanel.clear_registry
  CrymbleUI::Popup.clear_registry
end
