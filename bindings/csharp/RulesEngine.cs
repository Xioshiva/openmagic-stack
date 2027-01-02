// The rules engine for C#, also in Unity and Godot. Copy this file and the C library
// (`cargo build --release -p rules-ffi`) into your project: rules.dll on Windows,
// librules.so on Linux, librules.dylib on a Mac. In Unity it belongs into Assets/Plugins.
//
// Requests and answers are JSON texts, for whichever JSON library you like. docs/HOST.md
// lists the requests and docs/SESSION.md what an answer holds. Play.cs is an example.

using System;
using System.Runtime.InteropServices;
using System.Text;

/// <summary>Runs as many games as you like. Threads that share one wait for each other.</summary>
public sealed class RulesEngine : IDisposable
{
    IntPtr host = rules_new();

    public RulesEngine()
    {
        if (host == IntPtr.Zero) throw new InvalidOperationException("The rules engine did not start");
    }

    /// <summary>Sends a request and returns the answer, which may have the type "error".</summary>
    public string Ask(string request)
    {
        if (host == IntPtr.Zero) throw new ObjectDisposedException(nameof(RulesEngine));
        // The zero at the end is part of the text in C.
        IntPtr answer = rules_handle(host, Encoding.UTF8.GetBytes(request + "\0"));
        try
        {
            int length = 0;
            while (Marshal.ReadByte(answer, length) != 0) length++;
            var bytes = new byte[length];
            Marshal.Copy(answer, bytes, 0, length);
            return Encoding.UTF8.GetString(bytes);
        }
        finally
        {
            rules_free_text(answer);
        }
    }

    public void Dispose()
    {
        rules_free(host);
        host = IntPtr.Zero;
        GC.SuppressFinalize(this);
    }

    ~RulesEngine() => rules_free(host);

    const string Library = "rules";

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    static extern IntPtr rules_new();

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    static extern IntPtr rules_handle(IntPtr host, byte[] request);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    static extern void rules_free_text(IntPtr text);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    static extern void rules_free(IntPtr host);
}
