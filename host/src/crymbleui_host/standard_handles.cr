# The process's standard handles made usable before the runtime starts - on Windows; elsewhere this does nothing.
#
# A program of the Windows GUI subsystem starts without a console: its standard handles are null unless whoever
# started it passed some (a redirection, a pipe), and an inherited one can name a console the process is not attached
# to. Crystal's STDOUT and STDERR wrap whatever handle they find, and a write to an invalid one raises IO::Error: out
# of a warning crymbleui writes to STDERR (a duplicate widget id, a frame it degraded), or out of the runtime's own
# report of an unhandled exception, and the program ends there. On Unix the runtime itself opens /dev/null for a
# closed standard descriptor when it starts (`Crystal.main`); on Windows it does not. So the entry does the same
# before the runtime starts, derived from the handles themselves, whatever the program's subsystem: each standard
# handle that is not usable (null, INVALID_HANDLE_VALUE, or one GetFileType rejects) is replaced by one on NUL - what
# is written there is discarded, a read is at its end. A usable handle (a console, a file, a pipe) is kept, so output
# redirected by the starter still arrives. The process's handles change (SetStdHandle): the Rust side's own writes
# reach NUL too (its `println!` and `eprintln!` already pass over an invalid handle without an error).
#
# It runs before the runtime: no allocation, no exception, only system calls - and no constant that is initialized
# at run time (LibC::INVALID_HANDLE_VALUE and FILE_TYPE_UNKNOWN are such: their first read would need the runtime).
{% if flag?(:win32) %}
  lib LibCrymbleUIHostWin32
    fun SetStdHandle(nStdHandle : LibC::DWORD, hHandle : LibC::HANDLE) : LibC::BOOL
  end
{% end %}

module CrymbleUIHost::StandardHandles
  def self.replace_unusable : Nil
    {% if flag?(:win32) %}
      nul = StaticArray[0x4e_u16, 0x55_u16, 0x4c_u16, 0_u16] # "NUL", the null device
      {LibC::STD_INPUT_HANDLE, LibC::STD_OUTPUT_HANDLE, LibC::STD_ERROR_HANDLE}.each do |which|
        next if usable?(LibC.GetStdHandle(which))
        access = which == LibC::STD_INPUT_HANDLE ? LibC::GENERIC_READ : LibC::GENERIC_WRITE
        handle = LibC.CreateFileW(nul.to_unsafe, access, LibC::FILE_SHARE_READ | LibC::FILE_SHARE_WRITE, nil,
          LibC::OPEN_EXISTING, 0, LibC::HANDLE.null)
        LibCrymbleUIHostWin32.SetStdHandle(which, handle) unless invalid?(handle)
      end
    {% end %}
  end

  {% if flag?(:win32) %}
    # GetFileType answers FILE_TYPE_UNKNOWN (0) for a handle of no known type too, then without an error
    private def self.usable?(handle : LibC::HANDLE) : Bool
      return false if handle.null? || invalid?(handle)
      LibC.SetLastError(0)
      LibC.GetFileType(handle) != 0 || LibC.GetLastError == 0
    end

    # INVALID_HANDLE_VALUE, all bits set
    private def self.invalid?(handle : LibC::HANDLE) : Bool
      handle.address == UInt64::MAX
    end
  {% end %}
end
