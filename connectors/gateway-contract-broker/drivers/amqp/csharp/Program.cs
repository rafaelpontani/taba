// The C# driver of the broker gateway contract tests (connectors/gateway-contract-broker/README.md): reads the scenario
// files and runs each line through RabbitMQ.Client, the way an application would. Prints one `RESULT` line per scenario
// line. Client.cs holds the two client APIs (7.x asynchronous, 6.x synchronous).
//
//   dotnet gbdriver.dll --uri amqp://user:password@host:5672 --cred name=user:password ... \
//       --prefix gb-csharp-0101 --lang csharp --variant current --scenario file.scn ...
using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
using RabbitMQ.Client;

public static class Program
{
    static readonly Dictionary<string, string> Args = new Dictionary<string, string>();
    static readonly List<string> Files = new List<string>();
    static readonly Dictionary<string, string[]> Creds = new Dictionary<string, string[]>();
    static Uri baseUri;
    static readonly IAmqp Amqp = new Amqp();
    static string user, password, vhost;

    // ---- the connection the scenario lines share ------------------------------------------------------------------------

    static string UriNow()
    {
        var port = baseUri.Port < 0 ? 5672 : baseUri.Port;
        var u = "amqp://" + Uri.EscapeDataString(user) + ":" + Uri.EscapeDataString(password) + "@" + baseUri.Host + ":" + port;
        if (vhost != null) u += "/" + Uri.EscapeDataString(vhost);
        return u;
    }

    static async Task EnsureChannel()
    {
        if (!Amqp.ConnectionOpen) await Amqp.Connect(UriNow());
        if (!Amqp.ChannelOpen) await Amqp.OpenChannel(false);
    }

    /// <summary>A synchronous call after an asynchronous one (ack, nack, publish without confirms), so that a channel the
    /// broker closed in the meantime shows up on this line and not on the next one. It uses the channel of the call and
    /// never opens another: when the broker's close arrived first, EnsureChannel would open a new one, the declare would
    /// work there and the error would be lost (KI-043).</summary>
    static async Task Barrier()
    {
        var closed = Amqp.ClosedChannelReason();
        if (closed != null) throw closed;
        await EnsureChannel();
        await Amqp.DeclareExchange("amq.direct", "direct", true, false, false, null);
    }

    // ---- the scenario language -------------------------------------------------------------------------------------------

    static readonly Regex Variable = new Regex(@"\{p\}|\{lang\}|\{prev\}|\$([A-Za-z0-9_]+)\.([A-Za-z0-9_]+)");
    static readonly Regex Expect = new Regex(@"^([A-Za-z0-9_.-]+)(>=|<=|!=|=|~)(.*)$");

    static string Unquote(string s) => Uri.UnescapeDataString(s);

    static string Expand(string value, Dictionary<string, Dictionary<string, object>> vars)
    {
        var out_ = new StringBuilder();
        var last = 0;
        foreach (Match m in Variable.Matches(value))
        {
            out_.Append(Unquote(value.Substring(last, m.Index - last)));
            switch (m.Value)
            {
                case "{p}": out_.Append(Args["prefix"]); break;
                case "{lang}": out_.Append(Args["lang"]); break;
                case "{prev}": out_.Append(Args.TryGetValue("prev", out var p) ? p : ""); break;
                default:
                    if (vars.TryGetValue(m.Groups[1].Value, out var r) && r.TryGetValue(m.Groups[2].Value, out var v) && v != null)
                        out_.Append(Str(v));
                    break;
            }
            last = m.Index + m.Length;
        }
        out_.Append(Unquote(value.Substring(last)));
        return out_.ToString();
    }

    static string Str(object v) => v switch
    {
        null => "",
        bool b => b ? "true" : "false",
        IFormattable f => f.ToString(null, CultureInfo.InvariantCulture),
        _ => v.ToString(),
    };

    static List<string> Items(string raw, Dictionary<string, Dictionary<string, object>> vars) =>
        string.IsNullOrEmpty(raw) ? new List<string>() : raw.Split(',').Select(x => Expand(x, vars)).ToList();

    static string Check(Dictionary<string, object> r, List<string[]> expects)
    {
        foreach (var e in expects)
        {
            if (e[0] == "error") continue;
            var got = r.TryGetValue(e[0], out var v) ? Str(v) : "";
            bool ok;
            switch (e[1])
            {
                case "=": ok = e[2] == "*" ? got != "" : got == e[2]; break;
                case "!=": ok = got != e[2]; break;
                case "~": ok = got.Contains(e[2]); break;
                default:
                    ok = double.TryParse(got, NumberStyles.Float, CultureInfo.InvariantCulture, out var g)
                         && double.TryParse(e[2], NumberStyles.Float, CultureInfo.InvariantCulture, out var w)
                         && (e[1] == ">=" ? g >= w : g <= w);
                    break;
            }
            if (!ok) return $"{e[0]}{e[1]}{e[2]} but was '{(got.Length > 200 ? got.Substring(0, 200) : got)}'";
        }
        return null;
    }

    // ---- values: from the scenario to AMQP, from AMQP to the text the scenario compares -----------------------------------

    static object FieldValue(string type, string text) => type switch
    {
        "str" => text,
        "int" => int.Parse(text, CultureInfo.InvariantCulture),
        "long" => long.Parse(text, CultureInfo.InvariantCulture),
        "bool" => text == "true",
        "float" => double.Parse(text, CultureInfo.InvariantCulture),
        "bytes" => new BinaryTableValue(Convert.FromBase64String(text)),
        "timestamp" => new AmqpTimestamp(long.Parse(text, CultureInfo.InvariantCulture)),
        "table" or "array" => FromJson(JsonDocument.Parse(text).RootElement),
        _ => throw new ArgumentException("unknown field type " + type),
    };

    // JSON numbers that are integral and fit become 32-bit integers, as a table literal in an application would.
    static object FromJson(JsonElement e) => e.ValueKind switch
    {
        JsonValueKind.Object => e.EnumerateObject().ToDictionary(p => p.Name, p => FromJson(p.Value)),
        JsonValueKind.Array => e.EnumerateArray().Select(FromJson).ToList(),
        JsonValueKind.String => e.GetString(),
        JsonValueKind.True => true,
        JsonValueKind.False => false,
        JsonValueKind.Number => e.TryGetInt32(out var i) ? i : e.TryGetInt64(out var l) ? l : (object)e.GetDouble(),
        _ => null,
    };

    static Dictionary<string, object> FieldTable(List<string> entries)
    {
        if (entries.Count == 0) return null;
        var t = new Dictionary<string, object>();
        foreach (var entry in entries)
        {
            var parts = entry.Split(new[] { ':' }, 3);
            t[parts[0]] = FieldValue(parts[1], parts[2]);
        }
        return t;
    }

    // The .NET client reads a long string as bytes: in headers it is text (a byte array, 'x', is a BinaryTableValue).
    static object Plain(object v) => v switch
    {
        byte[] b => Encoding.UTF8.GetString(b),
        BinaryTableValue bt => "b64:" + Convert.ToBase64String(bt.Bytes),
        AmqpTimestamp ts => ts.UnixTime,
        IDictionary<string, object> d => new SortedDictionary<string, object>(d.ToDictionary(kv => kv.Key, kv => Plain(kv.Value)), StringComparer.Ordinal),
        IList l when v is not string => l.Cast<object>().Select(Plain).ToList(),
        decimal m => m.ToString(CultureInfo.InvariantCulture),
        _ => v,
    };

    static string Render(object v) => v switch
    {
        null => "",
        bool b => b ? "true" : "false",
        byte[] bytes => Encoding.UTF8.GetString(bytes),
        BinaryTableValue bt => "b64:" + Convert.ToBase64String(bt.Bytes),
        AmqpTimestamp ts => ts.UnixTime.ToString(CultureInfo.InvariantCulture),
        double d => d.ToString("R", CultureInfo.InvariantCulture),
        float f => f.ToString("R", CultureInfo.InvariantCulture),
        IDictionary<string, object> or IList when v is not string => JsonSerializer.Serialize(Plain(v), new JsonSerializerOptions { Encoder = System.Text.Encodings.Web.JavaScriptEncoder.UnsafeRelaxedJsonEscaping }),
        _ => Str(v),
    };

    static Props PropsOf(Dictionary<string, string> p, Dictionary<string, string> raw, Dictionary<string, Dictionary<string, object>> vars)
    {
        var props = new Props();
        if (p.TryGetValue("contentType", out var ct) && ct != "") props.ContentType = ct;
        foreach (var entry in Items(raw.GetValueOrDefault("props"), vars))
        {
            var i = entry.IndexOf(':');
            props.Fields[entry.Substring(0, i)] = entry.Substring(i + 1);
        }
        props.Headers = FieldTable(Items(raw.GetValueOrDefault("headers"), vars));
        return props;
    }

    static Dictionary<string, object> MessageFields(Message m, Dictionary<string, object> r)
    {
        r["empty"] = "false";
        r["tag"] = m.Tag;
        r["redelivered"] = m.Redelivered ? "true" : "false";
        r["exchange"] = m.Exchange;
        r["routingKey"] = m.RoutingKey;
        r["size"] = m.Body.Length;
        r["body"] = Encoding.UTF8.GetString(m.Body);
        r["bodyB64"] = Convert.ToBase64String(m.Body);
        r["contentType"] = m.ContentType;
        foreach (var kv in m.Props) r["prop_" + kv.Key] = kv.Value;
        // RabbitMQ.Client 7 with confirms tracks each publish in a header of its own (x-dotnet-pub-seq-no): it is the
        // client's, not the application's, so it is not counted (the gateway carries it like any other header).
        var headers = (m.Headers ?? new Dictionary<string, object>()).Where(kv => kv.Key != ClientSeqHeader).ToDictionary(kv => kv.Key, kv => kv.Value);
        r["headerNames"] = string.Join(",", (m.Headers ?? new Dictionary<string, object>()).Keys.OrderBy(k => k, StringComparer.Ordinal));
        r["headers"] = headers.Count;
        foreach (var kv in headers) r["header_" + kv.Key] = Render(kv.Value);
        if (headers.TryGetValue("x-death", out var death) && death is IList list && list.Count > 0 && list[0] is IDictionary<string, object> first)
        {
            r["xdeathReason"] = Render((first.TryGetValue("reason", out var reasonV) ? reasonV : null));
            r["xdeathQueue"] = Render((first.TryGetValue("queue", out var queueV) ? queueV : null));
            r["xdeathCount"] = Render((first.TryGetValue("count", out var countV) ? countV : null));
        }
        return r;
    }

    // ---- the operations --------------------------------------------------------------------------------------------------------

    const string ClientSeqHeader = "x-dotnet-pub-seq-no";

    static bool Flag(Dictionary<string, string> p, string key) => p.TryGetValue(key, out var v) && v == "true";

    static async Task<Dictionary<string, object>> PublishOne(string exchange, string key, byte[] body, Props props, bool mandatory)
    {
        await EnsureChannel();
        var o = await Amqp.Publish(exchange, key, mandatory, props, body);
        var r = new Dictionary<string, object> { ["returned"] = o.Returned ? "true" : "false", ["confirmed"] = Amqp.Confirm ? (o.Confirmed ? "true" : "false") : "" };
        if (o.Returned) r["replyCode"] = o.ReplyCode;
        if (!Amqp.Confirm) await Barrier();
        return r;
    }

    static Dictionary<string, object> Consumed(List<Message> got)
    {
        var r = new Dictionary<string, object>();
        var bodies = got.Select(m => Encoding.UTF8.GetString(m.Body)).ToList();
        if (got.Count > 0)
        {
            MessageFields(got[0], r);
            r["lastTag"] = got.Max(m => m.Tag);
        }
        else r["lastTag"] = "";
        r["count"] = got.Count;
        r["bodies"] = string.Join(",", bodies);
        r["sorted"] = string.Join(",", bodies.OrderBy(b => b, StringComparer.Ordinal));
        r["_tags"] = got.Select(m => m.Tag).ToList();
        return r;
    }

    static async Task<Dictionary<string, object>> Run(string op, Dictionary<string, string> p, Dictionary<string, string> raw, Dictionary<string, Dictionary<string, object>> vars)
    {
        var r = new Dictionary<string, object>();
        string P(string k, string d = "") => p.TryGetValue(k, out var v) ? v : d;
        switch (op)
        {
            case "useCredentials":
                await Amqp.CloseConnection();
                user = Creds[p["name"]][0];
                password = Creds[p["name"]][1];
                vhost = p.TryGetValue("vhost", out var vh) ? vh : null;
                return r;
            case "closeChannel":
                await EnsureChannel();
                await Amqp.CloseChannel();
                return r;
            case "closeConnection":
                await EnsureChannel();
                await Amqp.CloseConnection();
                return r;
            case "confirmSelect":
                await EnsureChannel();
                if (!Amqp.Confirm) await Amqp.OpenChannel(true);
                return r;
            case "txSelect":
                await EnsureChannel();
                await Amqp.TxSelect();
                return r;
            case "txCommit":
            {
                await EnsureChannel();
                var codes = await Amqp.TxCommit();
                r["returned"] = codes.Count > 0 ? "true" : "false";
                if (codes.Count > 0) r["replyCode"] = codes[codes.Count - 1];
                return r;
            }
            case "txRollback":
                await EnsureChannel();
                await Amqp.TxRollback();
                return r;
            case "qos":
                await EnsureChannel();
                await Amqp.Qos(ushort.Parse(p["prefetch"]), Flag(p, "global"));
                return r;
            case "declareQueue":
            {
                await EnsureChannel();
                var (queue, messages, consumers) = await Amqp.DeclareQueue(P("name"), Flag(p, "passive"), Flag(p, "durable"), Flag(p, "exclusive"), Flag(p, "autoDelete"), FieldTable(Items(raw.GetValueOrDefault("args"), vars)));
                r["queue"] = queue; r["messages"] = messages; r["consumers"] = consumers;
                return r;
            }
            case "deleteQueue":
                await EnsureChannel();
                r["messages"] = await Amqp.DeleteQueue(p["queue"], Flag(p, "ifUnused"), Flag(p, "ifEmpty"));
                return r;
            case "purgeQueue":
                await EnsureChannel();
                r["messages"] = await Amqp.PurgeQueue(p["queue"]);
                return r;
            case "declareExchange":
                await EnsureChannel();
                await Amqp.DeclareExchange(p["name"], P("type", "direct"), Flag(p, "passive"), Flag(p, "durable"), Flag(p, "autoDelete"), FieldTable(Items(raw.GetValueOrDefault("args"), vars)));
                return r;
            case "deleteExchange":
                await EnsureChannel();
                await Amqp.DeleteExchange(p["name"]);
                return r;
            case "bindQueue":
                await EnsureChannel();
                await Amqp.BindQueue(p["queue"], P("exchange"), P("key"), FieldTable(Items(raw.GetValueOrDefault("args"), vars)));
                return r;
            case "unbindQueue":
                await EnsureChannel();
                await Amqp.UnbindQueue(p["queue"], P("exchange"), P("key"), FieldTable(Items(raw.GetValueOrDefault("args"), vars)));
                return r;
            case "bindExchange":
                await EnsureChannel();
                await Amqp.BindExchange(p["destination"], p["source"], P("key"));
                return r;
            case "unbindExchange":
                await EnsureChannel();
                await Amqp.UnbindExchange(p["destination"], p["source"], P("key"));
                return r;
            case "publish":
            {
                var body = p.ContainsKey("bodyB64") ? Convert.FromBase64String(p["bodyB64"]) : Encoding.UTF8.GetBytes(P("body"));
                return await PublishOne(P("exchange"), P("key"), body, PropsOf(p, raw, vars), Flag(p, "mandatory"));
            }
            case "directReply":
            {
                // An RPC with direct reply-to on one channel: the requester consumes amq.rabbitmq.reply-to (no ack) and
                // publishes the request; the server takes it from the queue and answers to its reply_to.
                await EnsureChannel();
                var replies = new System.Collections.Concurrent.BlockingCollection<Message>();
                var requests = new System.Collections.Concurrent.BlockingCollection<Message>();
                var replyTag = await Amqp.StartConsumer("amq.rabbitmq.reply-to", true, replies.Add);
                var requestTag = await Amqp.StartConsumer(p["queue"], true, requests.Add);
                var request = new Props();
                request.Fields["replyTo"] = "amq.rabbitmq.reply-to";
                request.Fields["correlationId"] = "rpc-1";
                await Amqp.Publish("", p["queue"], false, request, Encoding.UTF8.GetBytes(P("body")));
                if (!requests.TryTake(out var got, TimeSpan.FromSeconds(10))) throw new Exception("the request never reached " + p["queue"]);
                var replyTo = got.Props.TryGetValue("replyTo", out var rt) ? (string)rt : "";
                var answer = new Props();
                if (got.Props.TryGetValue("correlationId", out var cid)) answer.Fields["correlationId"] = (string)cid;
                await Amqp.Publish("", replyTo, false, answer, Encoding.UTF8.GetBytes("re:" + Encoding.UTF8.GetString(got.Body)));
                r["replyTo"] = replyTo;
                r["reply"] = "";
                r["correlation"] = "";
                if (replies.TryTake(out var reply, TimeSpan.FromSeconds(10)))
                {
                    r["reply"] = Encoding.UTF8.GetString(reply.Body);
                    r["correlation"] = reply.Props.TryGetValue("correlationId", out var rc) ? (string)rc : "";
                }
                await Amqp.CancelConsumer(requestTag);
                await Amqp.CancelConsumer(replyTag);
                return r;
            }
            case "publishBig":
                return await PublishOne(P("exchange"), P("key"), Enumerable.Repeat((byte)'x', int.Parse(p["size"])).ToArray(), PropsOf(p, raw, vars), false);
            case "publishMany":
            {
                var ok = 0;
                foreach (var body in Items(raw["bodies"], vars))
                {
                    var one = await PublishOne(P("exchange"), P("key"), Encoding.UTF8.GetBytes(body), PropsOf(p, raw, vars), false);
                    if ((string)one["confirmed"] == "true") ok++;
                }
                r["ok"] = ok;
                return r;
            }
            case "get":
            {
                await EnsureChannel();
                var m = await Amqp.Get(p["queue"], Flag(p, "noAck"));
                if (m == null) { r["empty"] = "true"; return r; }
                MessageFields(m, r);
                r["messageCount"] = m.MessageCount;
                return r;
            }
            case "consume":
                await EnsureChannel();
                return Consumed(await Amqp.Collect(p["queue"], int.Parse(p["count"]), TimeSpan.FromSeconds(double.Parse(p["timeout"], CultureInfo.InvariantCulture)), Flag(p, "noAck"),
                    FieldTable(Items(raw.GetValueOrDefault("args"), vars))));
            case "drainAll":
            {
                var want = int.Parse(p["count"]);
                var deadline = DateTime.UtcNow + TimeSpan.FromSeconds(double.Parse(p["timeout"], CultureInfo.InvariantCulture));
                var got = new List<Message>();
                while (got.Count < want && DateTime.UtcNow < deadline)
                {
                    await EnsureChannel();
                    var left = deadline - DateTime.UtcNow;
                    var batch = await Amqp.Collect(p["queue"], want - got.Count, left > TimeSpan.FromSeconds(1) ? TimeSpan.FromSeconds(1) : (left < TimeSpan.FromMilliseconds(100) ? TimeSpan.FromMilliseconds(100) : left), false, null);
                    foreach (var m in batch) await Amqp.Ack(m.Tag, false);
                    got.AddRange(batch);
                }
                await Barrier();
                return Consumed(got);
            }
            case "ack":
                await EnsureChannel();
                await Amqp.Ack(ulong.Parse(p["tag"]), Flag(p, "multiple"));
                await Barrier();
                return r;
            case "ackAll":
            {
                var tags = (List<ulong>)vars[p["from"].TrimStart('$')]["_tags"];
                await EnsureChannel();
                foreach (var tag in tags) await Amqp.Ack(tag, false);
                await Barrier();
                r["count"] = tags.Count;
                return r;
            }
            case "nack":
                await EnsureChannel();
                await Amqp.Nack(ulong.Parse(p["tag"]), Flag(p, "multiple"), P("requeue") != "false");
                await Barrier();
                return r;
            case "reject":
                await EnsureChannel();
                await Amqp.Reject(ulong.Parse(p["tag"]), P("requeue") != "false");
                await Barrier();
                return r;
            default:
                throw new ArgumentException("unknown operation " + op);
        }
    }

    static bool Reachable()
    {
        try
        {
            using var c = new TcpClient();
            return c.ConnectAsync(baseUri.Host, baseUri.Port < 0 ? 5672 : baseUri.Port).Wait(3000) && c.Connected;
        }
        catch { return false; }
    }

    static async Task<int[]> RunFile(string path, Dictionary<string, Dictionary<string, object>> vars, bool unreachable)
    {
        var counts = new int[3];
        var name = Path.GetFileName(path);
        var lines = File.ReadAllLines(path, Encoding.UTF8);
        for (var i = 0; i < lines.Length; i++)
        {
            var text = lines[i].Trim();
            if (text == "" || text.StartsWith("#")) continue;
            var status = "PASS";
            var detail = "";
            var arrow = text.IndexOf(" => ", StringComparison.Ordinal);
            var head = arrow >= 0 ? text.Substring(0, arrow) : text;
            var tail = arrow >= 0 ? text.Substring(arrow + 4) : "";
            var parts = head.Split(new[] { ' ', '\t' }, StringSplitOptions.RemoveEmptyEntries);
            var op = parts[0];
            try
            {
                var p = new Dictionary<string, string>();
                var raw = new Dictionary<string, string>();
                foreach (var part in parts.Skip(1))
                {
                    var eq = part.IndexOf('=');
                    var k = eq >= 0 ? part.Substring(0, eq) : part;
                    var v = eq >= 0 ? part.Substring(eq + 1) : "";
                    raw[k] = v;
                    p[k] = Expand(v, vars);
                }
                var expects = new List<string[]>();
                string expected = null;
                foreach (var token in tail.Split(new[] { ' ', '\t' }, StringSplitOptions.RemoveEmptyEntries))
                {
                    var m = Expect.Match(token);
                    var e = new[] { m.Groups[1].Value, m.Groups[2].Value, Expand(m.Groups[3].Value, vars) };
                    expects.Add(e);
                    if (e[0] == "error") expected = e[2];
                }
                if (unreachable && op != "useCredentials") throw new SocketException();
                try
                {
                    var r = await Run(op, p, raw, vars);
                    if (expected != null) { status = "FAIL"; detail = "expected error " + expected + " but the call worked"; }
                    else
                    {
                        var problem = Check(r, expects);
                        if (problem != null) { status = "FAIL"; detail = problem; }
                    }
                    if (p.TryGetValue("as", out var asName)) vars[asName] = r;
                }
                catch (AmqpError e)
                {
                    if (expected != null && expected.Split('|').Contains(e.Code))
                    {
                        var problem = Check(new Dictionary<string, object> { ["closed"] = e.Closed }, expects);
                        if (problem != null) { status = "FAIL"; detail = "error " + e.Code + ", but " + problem; }
                    }
                    else { status = "FAIL"; detail = $"error {e.Code} ({e.Closed}): {(e.Text.Length > 160 ? e.Text.Substring(0, 160) : e.Text)}"; }
                }
            }
            catch (Exception e)
            {
                if (unreachable) { status = "CONNECT"; detail = e.GetType().Name; }
                else
                {
                    status = "FAIL";
                    detail = e.GetType().Name + ": " + (e.Message.Length > 200 ? e.Message.Substring(0, 200) : e.Message);
                    try { await Amqp.CloseConnection(); } catch { }
                }
            }
            counts[status == "PASS" ? 0 : status == "FAIL" ? 1 : 2]++;
            Console.WriteLine($"RESULT {status} {name}:{i + 1} {op}{(detail == "" ? "" : " :: " + detail)}");
        }
        return counts;
    }

    public static async Task<int> Main(string[] argv)
    {
        for (var i = 0; i + 1 < argv.Length; i += 2)
        {
            var key = argv[i].Substring(2);
            var value = argv[i + 1];
            if (key == "scenario") Files.Add(value);
            else if (key == "cred")
            {
                var eq = value.IndexOf('=');
                var pair = value.Substring(eq + 1);
                var colon = pair.IndexOf(':');
                Creds[value.Substring(0, eq)] = new[] { pair.Substring(0, colon), pair.Substring(colon + 1) };
            }
            else Args[key] = value;
        }
        baseUri = new Uri(Args["uri"]);
        var info = baseUri.UserInfo;
        user = Unquote(info.Substring(0, info.IndexOf(':')));
        password = Unquote(info.Substring(info.IndexOf(':') + 1));
        var unreachable = !Reachable();
        var vars = new Dictionary<string, Dictionary<string, object>>();
        var total = new int[3];
        foreach (var f in Files)
        {
            var c = await RunFile(f, vars, unreachable);
            for (var k = 0; k < 3; k++) total[k] += c[k];
        }
        try { await Amqp.CloseConnection(); } catch { }
        Console.WriteLine($"SUMMARY lang={Args["lang"]} variant={Args.GetValueOrDefault("variant", "")} client=RabbitMQ.Client-{Amqp.Version} pass={total[0]} fail={total[1]} connect={total[2]}");
        return 0;
    }
}
