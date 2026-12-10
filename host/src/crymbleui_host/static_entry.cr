# THE STATIC LIBRARY's one symbol. A foreign `main` links this program as a static library (built with
# -Dwithout_main) and calls `crymbleui_main_v1` once: the Crystal runtime starts through `Crystal.main` (its path for
# a custom main), the top-level code runs, then `entry` gets the table INSIDE `CrymbleUI.on_gui_thread`, so the
# entry, every table call and every callback - headless or in a window - run on crymbleui's one pinned GUI thread
# while the calling thread waits. `_v1` is the boundary's major version: a foreign side of another one does not link.
# First, before the runtime starts, the standard handles are made usable (standard_handles.cr: on Windows a program
# without a console has none).
require "./abi"
require "./standard_handles"

fun crymbleui_main_v1(argc : Int32, argv : UInt8**, entry : Void*, data : Void*) : Int32
  CrymbleUIHost::StandardHandles.replace_unusable
  status = 0
  crystal = Crystal.main do
    Crystal.main_user_code(argc, argv)
    CrymbleUI.on_gui_thread do
      status = Proc(LibCrymbleUI::Table*, Void*, Int32).new(entry, Pointer(Void).null).call(CrymbleUIHost::ABI.table, data)
    end
  end
  crystal != 0 ? crystal : status
end
