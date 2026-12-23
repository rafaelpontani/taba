// The Kafka driver of the broker gateway contract tests in C# (connectors/gateway-contract-broker/README.md): reads the
// scenario files and runs each line through Confluent.Kafka (librdkafka), the way an application would. Prints one
// `RESULT` line per scenario line and a `SUMMARY`.
//
//   dotnet gbdriver.dll --uri kafka://host:9092 --prefix P --lang csharp --variant current --cred ok=user:password [--prev LANG] --scenario FILE...

using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Threading.Tasks;
using Confluent.Kafka;
using Confluent.Kafka.Admin;

static class Program
{
    const int TimeoutMs = 15000;
    static readonly Dictionary<string, string> Args = new();
    static readonly Dictionary<string, (string User, string Pass)> Creds = new();
    static readonly List<string> Files = new();
    static IAdminClient admin;
    static readonly Dictionary<string, IProducer<byte[], byte[]>> Producers = new();
    static int fetches;

    /// <summary>A refusal with the Kafka error name.</summary>
    sealed class OpError : Exception
    {
        public OpError(string name) : base(name) => Name = name;
        public string Name { get; }
    }

    /// <summary>Nothing answers at the bootstrap address.</summary>
    sealed class Unreachable : Exception
    {
        public Unreachable(string detail) : base(detail) { }
    }

    static T Config<T>(T c) where T : ClientConfig
    {
        var (user, pass) = Creds["ok"];
        c.BootstrapServers = Args["uri"].Split("://", 2)[1];
        c.SecurityProtocol = SecurityProtocol.SaslPlaintext;
        c.SaslMechanism = SaslMechanism.Plain;
        c.SaslUsername = user;
        c.SaslPassword = pass;
        c.SocketTimeoutMs = 10000;
        return c;
    }

    /// <summary>The Kafka name of an error code: librdkafka's enum in upper snake case, with its few names of its own.</summary>
    static Exception KafkaError(Error error)
    {
        switch (error.Code)
        {
            case ErrorCode.Local_Transport:
            case ErrorCode.Local_AllBrokersDown:
                return new Unreachable(error.Reason);
            case ErrorCode.UnknownTopicOrPart:
            case ErrorCode.Local_UnknownTopic:
            case ErrorCode.Local_UnknownPartition:
                return new OpError("UNKNOWN_TOPIC_OR_PARTITION");
        }
        var name = Regex.Replace(error.Code.ToString(), "(?<=[a-z0-9])([A-Z])", "_$1").ToUpperInvariant();
        return new OpError(name);
    }

    static string Text(byte[] b) => b == null ? "-" : Encoding.UTF8.GetString(b);

    static string Decode(string s) => Uri.UnescapeDataString(s);

    static async Task<Dictionary<string, string>> CreateTopic(Dictionary<string, string> f)
    {
        var configs = new Dictionary<string, string>();
        foreach (var pair in f.GetValueOrDefault("config", "").Split(',', StringSplitOptions.RemoveEmptyEntries))
        {
            var i = pair.IndexOf(':');
            configs[pair[..i]] = pair[(i + 1)..];
        }
        try
        {
            await admin.CreateTopicsAsync(new[] { new TopicSpecification { Name = f["name"], NumPartitions = int.Parse(f["partitions"]), ReplicationFactor = 1, Configs = configs } });
        }
        catch (CreateTopicsException e)
        {
            throw KafkaError(e.Results[0].Error);
        }
        return new();
    }

    static Task<Dictionary<string, string>> DescribeTopic(Dictionary<string, string> f)
    {
        Metadata meta;
        try
        {
            meta = admin.GetMetadata(f["name"], TimeSpan.FromMilliseconds(TimeoutMs));
        }
        catch (KafkaException e)
        {
            throw KafkaError(e.Error);
        }
        var topic = meta.Topics.Single(t => t.Topic == f["name"]);
        if (topic.Error.IsError) throw KafkaError(topic.Error);
        return Task.FromResult(new Dictionary<string, string> { ["partitions"] = topic.Partitions.Count.ToString() });
    }

    static async Task<Dictionary<string, string>> CreatePartitions(Dictionary<string, string> f)
    {
        try
        {
            await admin.CreatePartitionsAsync(new[] { new PartitionsSpecification { Topic = f["name"], IncreaseTo = int.Parse(f["count"]) } });
        }
        catch (CreatePartitionsException e)
        {
            throw KafkaError(e.Results[0].Error);
        }
        return new();
    }

    static async Task<Dictionary<string, string>> DeleteTopic(Dictionary<string, string> f)
    {
        try
        {
            await admin.DeleteTopicsAsync(new[] { f["name"] });
        }
        catch (DeleteTopicsException e)
        {
            throw KafkaError(e.Results[0].Error);
        }
        return new();
    }

    static IProducer<byte[], byte[]> Producer(string compression)
    {
        compression ??= "none";
        if (!Producers.TryGetValue(compression, out var p))
        {
            var config = Config(new ProducerConfig
            {
                Acks = Acks.All,
                LingerMs = 0,
                MessageTimeoutMs = TimeoutMs,
                CompressionType = compression switch
                {
                    "gzip" => CompressionType.Gzip,
                    "snappy" => CompressionType.Snappy,
                    "lz4" => CompressionType.Lz4,
                    "zstd" => CompressionType.Zstd,
                    _ => CompressionType.None,
                },
            });
            p = new ProducerBuilder<byte[], byte[]>(config).SetLogHandler((_, _) => { }).Build();
            Producers[compression] = p;
        }
        return p;
    }

    static async Task<Dictionary<string, string>> Produce(Dictionary<string, string> f)
    {
        var message = new Message<byte[], byte[]>
        {
            Key = f.TryGetValue("key", out var key) ? Encoding.UTF8.GetBytes(key) : null,
            Value = Encoding.UTF8.GetBytes(Decode(f["value"])),
            Headers = new Headers(),
        };
        foreach (var pair in f.GetValueOrDefault("headers", "").Split(',', StringSplitOptions.RemoveEmptyEntries))
        {
            var i = pair.IndexOf(':');
            message.Headers.Add(pair[..i], Encoding.UTF8.GetBytes(pair[(i + 1)..]));
        }
        try
        {
            var result = await Producer(f.GetValueOrDefault("compression")).ProduceAsync(new TopicPartition(f["topic"], int.Parse(f["partition"])), message);
            return new() { ["offset"] = result.Offset.Value.ToString() };
        }
        catch (ProduceException<byte[], byte[]> e)
        {
            throw KafkaError(e.Error);
        }
    }

    static IConsumer<byte[], byte[]> Consumer(string group, string isolation = null) =>
        new ConsumerBuilder<byte[], byte[]>(Config(new ConsumerConfig
        {
            GroupId = group,
            AutoOffsetReset = AutoOffsetReset.Earliest,
            EnableAutoCommit = false,
            IsolationLevel = isolation switch
            {
                "read_committed" => IsolationLevel.ReadCommitted,
                "read_uncommitted" => IsolationLevel.ReadUncommitted,
                _ => null,
            },
        })).SetLogHandler((_, _) => { }).Build();

    static List<ConsumeResult<byte[], byte[]>> Poll(IConsumer<byte[], byte[]> c, int count, int ms)
    {
        var records = new List<ConsumeResult<byte[], byte[]>>();
        var deadline = DateTime.UtcNow.AddMilliseconds(ms);
        while (records.Count < count && DateTime.UtcNow < deadline)
        {
            try
            {
                var r = c.Consume(500);
                if (r != null && !r.IsPartitionEOF) records.Add(r);
            }
            catch (ConsumeException e)
            {
                throw KafkaError(e.Error);
            }
        }
        return records;
    }

    static Task<Dictionary<string, string>> Fetch(Dictionary<string, string> f)
    {
        // librdkafka needs a group id even to read without a group: one of its own, never joined (Assign, no commits).
        using var c = Consumer($"{Args["prefix"]}-fetch-{Interlocked.Increment(ref fetches)}", f.GetValueOrDefault("isolation"));
        c.Assign(new TopicPartitionOffset(f["topic"], int.Parse(f["partition"]), long.Parse(f["offset"])));
        var records = Poll(c, int.Parse(f["count"]), int.Parse(f.GetValueOrDefault("wait", TimeoutMs.ToString())));
        c.Close();
        var last = records.LastOrDefault();
        return Task.FromResult(new Dictionary<string, string>
        {
            ["values"] = string.Join(",", records.Select(r => Text(r.Message.Value))),
            ["keys"] = string.Join(",", records.Select(r => Text(r.Message.Key))),
            ["headers"] = last == null ? "" : string.Join(",", last.Message.Headers.Select(h => h.Key + ":" + Text(h.GetValueBytes()))),
        });
    }

    static Task<Dictionary<string, string>> ListOffset(Dictionary<string, string> f)
    {
        using var c = Consumer($"{Args["prefix"]}-offsets");
        try
        {
            var w = c.QueryWatermarkOffsets(new TopicPartition(f["topic"], int.Parse(f["partition"])), TimeSpan.FromMilliseconds(TimeoutMs));
            return Task.FromResult(new Dictionary<string, string> { ["offset"] = (f["at"] == "earliest" ? w.Low : w.High).Value.ToString() });
        }
        catch (KafkaException e)
        {
            throw KafkaError(e.Error);
        }
    }

    static Task<Dictionary<string, string>> GroupConsume(Dictionary<string, string> f)
    {
        using var c = Consumer(f["group"]);
        c.Subscribe(f["topic"]);
        var values = Poll(c, int.Parse(f["count"]), 2 * TimeoutMs).Select(r => Text(r.Message.Value)).OrderBy(v => v, StringComparer.Ordinal).ToList();
        try
        {
            c.Commit();
        }
        catch (KafkaException e)
        {
            throw KafkaError(e.Error);
        }
        c.Close();
        return Task.FromResult(new Dictionary<string, string> { ["values"] = string.Join(",", values) });
    }

    static Task<Dictionary<string, string>> Committed(Dictionary<string, string> f)
    {
        using var c = Consumer(f["group"]);
        try
        {
            var o = c.Committed(new[] { new TopicPartition(f["topic"], int.Parse(f["partition"])) }, TimeSpan.FromMilliseconds(TimeoutMs)).Single();
            var offset = o.Offset == Offset.Unset ? -1 : o.Offset.Value;
            return Task.FromResult(new Dictionary<string, string> { ["offset"] = offset.ToString() });
        }
        catch (KafkaException e)
        {
            throw KafkaError(e.Error);
        }
        finally
        {
            c.Close();
        }
    }

    static readonly Dictionary<string, IProducer<byte[], byte[]>> TxnProducers = new();

    /// <summary>A producer that lost its transactional.id: the clients name it in more than one way.</summary>
    static Exception TxnError(KafkaException e) => e.Error.Code switch
    {
        ErrorCode.Local_Fenced or ErrorCode.ProducerFenced or ErrorCode.InvalidProducerEpoch => new OpError("FENCED"),
        _ => KafkaError(e.Error),
    };

    static IProducer<byte[], byte[]> TxnProducer(string id, string timeout)
    {
        var config = Config(new ProducerConfig { TransactionalId = id, LingerMs = 0, TransactionTimeoutMs = int.Parse(timeout ?? "60000") });
        // librdkafka refuses a socket timeout above the transaction's.
        config.SocketTimeoutMs = Math.Min(10000, config.TransactionTimeoutMs.Value);
        var p = new ProducerBuilder<byte[], byte[]>(config).SetLogHandler((_, _) => { }).SetErrorHandler((_, _) => { }).Build();
        p.InitTransactions(TimeSpan.FromMilliseconds(TimeoutMs));
        return p;
    }

    static Task<Dictionary<string, string>> Txn(Action action)
    {
        try
        {
            action();
            return Task.FromResult(new Dictionary<string, string>());
        }
        catch (KafkaException e)
        {
            throw TxnError(e);
        }
    }

    static Task<Dictionary<string, string>> TxnBegin(Dictionary<string, string> f) => Txn(() =>
    {
        if (!TxnProducers.ContainsKey(f["name"])) TxnProducers[f["name"]] = TxnProducer(f["id"], f.GetValueOrDefault("timeout"));
        TxnProducers[f["name"]].BeginTransaction();
    });

    static async Task<Dictionary<string, string>> TxnProduce(Dictionary<string, string> f)
    {
        try
        {
            var message = new Message<byte[], byte[]> { Value = Encoding.UTF8.GetBytes(Decode(f["value"])) };
            var r = await TxnProducers[f["name"]].ProduceAsync(new TopicPartition(f["topic"], int.Parse(f["partition"])), message);
            return new() { ["offset"] = r.Offset.Value.ToString() };
        }
        catch (KafkaException e)
        {
            throw TxnError(e);
        }
    }

    static Task<Dictionary<string, string>> TxnCommit(Dictionary<string, string> f) =>
        Txn(() => TxnProducers[f["name"]].CommitTransaction(TimeSpan.FromMilliseconds(TimeoutMs)));

    static Task<Dictionary<string, string>> TxnAbort(Dictionary<string, string> f) =>
        Txn(() => TxnProducers[f["name"]].AbortTransaction(TimeSpan.FromMilliseconds(TimeoutMs)));

    static Task<Dictionary<string, string>> TxnTransform(Dictionary<string, string> f)
    {
        var limit = TimeSpan.FromMilliseconds(TimeoutMs);
        using var input = Consumer(f["group"], "read_committed");
        try
        {
            using var output = TxnProducer(f["id"], null);
            input.Subscribe(f["from"]);
            var records = Poll(input, int.Parse(f["count"]), 2 * TimeoutMs);
            output.BeginTransaction();
            foreach (var r in records)
            {
                output.Produce(new TopicPartition(f["to"], 0), new Message<byte[], byte[]> { Value = Encoding.UTF8.GetBytes("t-" + Text(r.Message.Value)) });
            }
            var next = records.GroupBy(r => r.TopicPartition).Select(g => new TopicPartitionOffset(g.Key, g.Max(r => r.Offset.Value) + 1));
            output.SendOffsetsToTransaction(next, input.ConsumerGroupMetadata, limit);
            if (f["end"] == "commit") output.CommitTransaction(limit);
            else output.AbortTransaction(limit);
            return Task.FromResult(new Dictionary<string, string> { ["values"] = string.Join(",", records.Select(r => Text(r.Message.Value))) });
        }
        catch (KafkaException e)
        {
            throw TxnError(e);
        }
        finally
        {
            input.Close();
        }
    }

    static async Task<Dictionary<string, string>> DescribeConfig(Dictionary<string, string> f)
    {
        try
        {
            var results = await admin.DescribeConfigsAsync(new[] { new ConfigResource { Type = ResourceType.Topic, Name = f["topic"] } });
            var value = results[0].Entries.TryGetValue(f["key"], out var entry) && entry.Value != null ? entry.Value : "-";
            return new Dictionary<string, string> { ["value"] = value };
        }
        catch (DescribeConfigsException e)
        {
            throw KafkaError(e.Results[0].Error);
        }
    }

    static async Task<Dictionary<string, string>> AlterConfig(Dictionary<string, string> f)
    {
        var resource = new ConfigResource { Type = ResourceType.Topic, Name = f["topic"] };
        var change = new ConfigEntry { Name = f["key"], Value = f["value"], IncrementalOperation = AlterConfigOpType.Set };
        try
        {
            await admin.IncrementalAlterConfigsAsync(new Dictionary<ConfigResource, List<ConfigEntry>> { [resource] = new() { change } });
        }
        catch (IncrementalAlterConfigsException e)
        {
            throw KafkaError(e.Results[0].Error);
        }
        return new();
    }

    static async Task<Dictionary<string, string>> ListGroups(Dictionary<string, string> f)
    {
        try
        {
            var result = await admin.ListConsumerGroupsAsync();
            var listed = result.Valid.Any(g => g.GroupId == f["group"]);
            return new Dictionary<string, string> { ["listed"] = listed ? "yes" : "no" };
        }
        catch (KafkaException e)
        {
            throw KafkaError(e.Error);
        }
    }

    static async Task<Dictionary<string, string>> DescribeGroup(Dictionary<string, string> f)
    {
        try
        {
            var result = await admin.DescribeConsumerGroupsAsync(new[] { f["group"] });
            var group = result.ConsumerGroupDescriptions.Single(g => g.GroupId == f["group"]);
            if (group.Error.IsError) throw KafkaError(group.Error);
            return new Dictionary<string, string>
            {
                ["state"] = group.State.ToString().ToLowerInvariant(),
                ["members"] = group.Members.Count.ToString(),
            };
        }
        catch (DescribeConsumerGroupsException e)
        {
            throw KafkaError(e.Results.ConsumerGroupDescriptions[0].Error);
        }
    }

    static readonly Dictionary<string, Func<Dictionary<string, string>, Task<Dictionary<string, string>>>> Ops = new()
    {
        ["createTopic"] = CreateTopic, ["describeTopic"] = DescribeTopic, ["createPartitions"] = CreatePartitions,
        ["deleteTopic"] = DeleteTopic, ["produce"] = Produce, ["fetch"] = Fetch, ["listOffset"] = ListOffset,
        ["groupConsume"] = GroupConsume, ["committed"] = Committed, ["describeConfig"] = DescribeConfig,
        ["alterConfig"] = AlterConfig, ["listGroups"] = ListGroups, ["describeGroup"] = DescribeGroup,
        ["txnBegin"] = TxnBegin, ["txnProduce"] = TxnProduce, ["txnCommit"] = TxnCommit, ["txnAbort"] = TxnAbort,
        ["txnTransform"] = TxnTransform,
    };
    // Metadata travels to the other parts of a cluster: a describe after a create or a delete may see the old state for a moment.
    static readonly HashSet<string> Eventual = new() { "describeTopic", "describeConfig", "listGroups", "describeGroup" };

    static string Substitute(string s) =>
        s.Replace("{p}", Args["prefix"]).Replace("{lang}", Args["lang"]).Replace("{prev}", Args.GetValueOrDefault("prev", ""));

    static Dictionary<string, string> Fields(string text)
    {
        var out_ = new Dictionary<string, string>();
        foreach (var t in text.Split(' ', StringSplitOptions.RemoveEmptyEntries))
        {
            var i = t.IndexOf('=');
            out_[t[..i]] = t[(i + 1)..];
        }
        return out_;
    }

    static string Compare(string op, Dictionary<string, string> expected, Dictionary<string, string> got)
    {
        foreach (var (k, raw) in expected)
        {
            var want = Decode(raw);
            if (op == "groupConsume" && k == "values") want = string.Join(",", want.Split(',').OrderBy(v => v, StringComparer.Ordinal));
            var have = got.GetValueOrDefault(k);
            if (want != have) return $"{k}: expected '{want}', got '{have}'";
        }
        return null;
    }

    static async Task<(string, string)> RunLine(string op, Dictionary<string, string> f, Dictionary<string, string> expected)
    {
        expected.Remove("error", out var wantError);
        var deadline = DateTime.UtcNow.AddMilliseconds(Eventual.Contains(op) || f.GetValueOrDefault("stable") == "yes" ? 60000 : 0);
        while (true)
        {
            string detail;
            try
            {
                var got = await Ops[op](f);
                detail = wantError != null ? $"expected error {wantError}, it succeeded" : Compare(op, expected, got);
            }
            catch (OpError e)
            {
                detail = e.Name == wantError ? null : "error " + e.Name;
            }
            if (detail == null) return ("PASS", "");
            if (DateTime.UtcNow >= deadline) return ("FAIL", detail);
            await Task.Delay(500);
        }
    }

    static async Task<int> Main(string[] argv)
    {
        for (var i = 0; i + 1 < argv.Length; i += 2)
        {
            var key = argv[i][2..];
            var value = argv[i + 1];
            if (key == "cred")
            {
                var eq = value.IndexOf('=');
                var colon = value.IndexOf(':', eq);
                Creds[value[..eq]] = (value[(eq + 1)..colon], value[(colon + 1)..]);
            }
            else if (key == "scenario") Files.Add(value);
            else Args[key] = value;
        }
        admin = new AdminClientBuilder(Config(new AdminClientConfig())).SetLogHandler((_, _) => { }).Build();
        var total = new Dictionary<string, int> { ["PASS"] = 0, ["FAIL"] = 0, ["CONNECT"] = 0 };
        foreach (var file in Files)
        {
            var lines = File.ReadAllLines(file, Encoding.UTF8);
            var name = Path.GetFileName(file);
            for (var n = 0; n < lines.Length; n++)
            {
                var line = lines[n].Trim();
                if (line.Length == 0 || line.StartsWith('#')) continue;
                var sides = Substitute(line).Split(" => ", 2);
                var left = sides[0].Trim();
                var space = left.IndexOf(' ');
                var op = space < 0 ? left : left[..space];
                string status, detail;
                try
                {
                    (status, detail) = await RunLine(op, Fields(space < 0 ? "" : left[space..]), Fields(sides.Length > 1 ? sides[1] : ""));
                }
                catch (Unreachable e)
                {
                    (status, detail) = ("CONNECT", e.Message);
                }
                catch (Exception e)
                {
                    (status, detail) = ("FAIL", $"{e.GetType().Name}: {e.Message}");
                }
                total[status]++;
                Console.WriteLine($"RESULT {status} {name}:{n + 1} {op}{(detail.Length == 0 ? "" : " :: " + detail)}");
            }
        }
        Console.WriteLine($"SUMMARY lang={Args["lang"]} variant={Args.GetValueOrDefault("variant", "")} client=Confluent.Kafka-{typeof(IProducer<,>).Assembly.GetName().Version}/librdkafka-{Library.VersionString} pass={total["PASS"]} fail={total["FAIL"]} connect={total["CONNECT"]}");
        foreach (var p in Producers.Values) p.Dispose();
        admin.Dispose();
        return 0;
    }
}
