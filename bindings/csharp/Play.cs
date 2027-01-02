// Play against the bot in the terminal. In the folder of this file, with .NET 8 or later:
//
//     dotnet run
//
// and the C library beside the program or on LD_LIBRARY_PATH (PATH on Windows).
// `dotnet run -- 0` always takes the first option, to see that everything works.

using System;
using System.Text.Json;
using System.Text.Json.Nodes;

static class Play
{
    static JsonNode Ask(RulesEngine engine, object request)
    {
        JsonNode answer = JsonNode.Parse(engine.Ask(JsonSerializer.Serialize(request)))!;
        if ((string?)answer["type"] == "error") throw new Exception((string?)answer["message"]);
        return answer;
    }

    static void Main(string[] args)
    {
        using var engine = new RulesEngine();
        var seats = new object[] { new { name = "You", deck = "red-green" }, new { deck = "white-black-blue", bot = "rules" } };
        int game = (int)Ask(engine, new { type = "start", seats })["game"]!;
        JsonNode state = Ask(engine, new { type = "look", game, seat = 0 });
        while (true)
        {
            foreach (JsonNode? happened in state["events"]!.AsArray())
                if ((string?)happened!["text"] is { Length: > 0 } text) Console.WriteLine(text);
            if (state["decision"] is not JsonNode decision) break;
            Console.WriteLine($"\n{decision["question"]}");
            foreach (JsonNode? option in decision["options"]!.AsArray())
                Console.WriteLine($"  {option!["index"]}: {option["text"]}");
            string typed = args.Length > 0 ? args[0] : Console.ReadLine() ?? "";
            int.TryParse(typed, out int index);
            int last = decision["options"]!.AsArray().Count - 1;
            int revision = (int)state["revision"]!, seen = (int)state["seen"]!;
            state = Ask(engine, new { type = "choose", game, seat = 0, option = Math.Clamp(index, 0, last), revision, seen });
        }
        Console.WriteLine($"Result: {state["view"]!["result"]!.ToJsonString()}");
    }
}
