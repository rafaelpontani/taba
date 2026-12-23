// The two RabbitMQ.Client APIs behind one interface: 7.x is asynchronous only (CLIENT7), 6.x is synchronous. The scenario
// code in Program.cs is written once against IAmqp.
using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using RabbitMQ.Client;
using RabbitMQ.Client.Events;
using RabbitMQ.Client.Exceptions;

public sealed class Message
{
    public ulong Tag;
    public bool Redelivered;
    public string Exchange = "";
    public string RoutingKey = "";
    public uint MessageCount;
    public byte[] Body = Array.Empty<byte>();
    public Dictionary<string, object> Props = new Dictionary<string, object>();
    public IDictionary<string, object> Headers;
    public string ContentType = "";
}

public sealed class Props
{
    public string ContentType;
    public Dictionary<string, string> Fields = new Dictionary<string, string>();
    public Dictionary<string, object> Headers;
}

/// <summary>An answer of the broker that closed the channel or the connection.</summary>
public sealed class AmqpError : Exception
{
    public readonly string Code;
    public readonly string Closed;
    public readonly string Text;

    public AmqpError(int code, string closed, string text) : base(code + " " + closed + ": " + text)
    {
        Code = code.ToString();
        Closed = closed;
        Text = text ?? "";
    }
}

public sealed class PublishOutcome
{
    public bool Confirmed;
    public bool Returned;
    public int ReplyCode;
}

public interface IAmqp
{
    string Version { get; }
    Task Connect(string uri);
    bool ConnectionOpen { get; }
    bool ChannelOpen { get; }
    Task OpenChannel(bool confirm);
    bool Confirm { get; }
    /// <summary>The close of the channel in use when the broker closed it, or null when it is open or there is none.</summary>
    AmqpError ClosedChannelReason();
    Task CloseChannel();
    Task CloseConnection();
    Task<(string queue, uint messages, uint consumers)> DeclareQueue(string name, bool passive, bool durable, bool exclusive, bool autoDelete, IDictionary<string, object> args);
    Task<uint> DeleteQueue(string name, bool ifUnused, bool ifEmpty);
    Task<uint> PurgeQueue(string name);
    Task DeclareExchange(string name, string type, bool passive, bool durable, bool autoDelete, IDictionary<string, object> args);
    Task DeleteExchange(string name);
    Task BindQueue(string queue, string exchange, string key, IDictionary<string, object> args);
    Task UnbindQueue(string queue, string exchange, string key, IDictionary<string, object> args);
    Task BindExchange(string destination, string source, string key);
    Task UnbindExchange(string destination, string source, string key);
    Task<PublishOutcome> Publish(string exchange, string key, bool mandatory, Props props, byte[] body);
    Task<Message> Get(string queue, bool noAck);
    Task<List<Message>> Collect(string queue, int count, TimeSpan timeout, bool noAck, IDictionary<string, object> args);
    /// <summary>Starts a consumer that hands each delivery to <paramref name="received"/>; returns its tag.</summary>
    Task<string> StartConsumer(string queue, bool noAck, Action<Message> received);
    Task CancelConsumer(string tag);
    Task Ack(ulong tag, bool multiple);
    Task Nack(ulong tag, bool multiple, bool requeue);
    Task Reject(ulong tag, bool requeue);
    Task Qos(ushort prefetch, bool global);
    Task TxSelect();
    /// <summary>Commits; the reply codes of the messages the broker returned with the commit.</summary>
    Task<List<int>> TxCommit();
    Task TxRollback();
}

#if CLIENT7
internal static class PropsCopy
{
    public static void Read(IReadOnlyBasicProperties p, Message m)
    {
        m.ContentType = p.ContentType ?? "";
        if (p.IsContentEncodingPresent()) m.Props["contentEncoding"] = p.ContentEncoding;
        if (p.IsCorrelationIdPresent()) m.Props["correlationId"] = p.CorrelationId;
        if (p.IsReplyToPresent()) m.Props["replyTo"] = p.ReplyTo;
        if (p.IsMessageIdPresent()) m.Props["messageId"] = p.MessageId;
        if (p.IsTimestampPresent()) m.Props["timestamp"] = p.Timestamp.UnixTime;
        if (p.IsTypePresent()) m.Props["type"] = p.Type;
        if (p.IsAppIdPresent()) m.Props["appId"] = p.AppId;
        if (p.IsDeliveryModePresent()) m.Props["deliveryMode"] = (int)p.DeliveryMode;
        if (p.IsPriorityPresent()) m.Props["priority"] = (int)p.Priority;
        if (p.IsExpirationPresent()) m.Props["expiration"] = p.Expiration;
        if (p.IsUserIdPresent()) m.Props["userId"] = p.UserId;
        m.Headers = p.Headers == null ? null : new Dictionary<string, object>(p.Headers);
    }
}

#endif

#if CLIENT7
public sealed class Amqp : IAmqp
{
    IConnection conn;
    IChannel ch;
    bool confirm;
    readonly List<int> returned = new List<int>();

    public string Version => typeof(IConnection).Assembly.GetName().Version.ToString();
    public bool ConnectionOpen => conn != null && conn.IsOpen;
    public bool ChannelOpen => ch != null && ch.IsOpen;
    public bool Confirm => confirm;

    public AmqpError ClosedChannelReason()
    {
        if (ch == null || ch.IsOpen) return null;
        var r = ch.CloseReason;
        ch = null;
        confirm = false;
        if (r == null) return new AmqpError(0, "channel", "the channel is closed");
        var closed = (conn == null || !conn.IsOpen || r.ClassId == 10) ? "connection" : "channel";
        if (closed == "connection") conn = null;
        return new AmqpError(r.ReplyCode, closed, r.ReplyText);
    }

    static Exception Translate(Exception e, IConnection conn)
    {
        for (var x = e; x != null; x = x.InnerException)
        {
            if (x is AmqpError) return x;
            if (x is AuthenticationFailureException) return new AmqpError(403, "connection", x.Message);
            if (x is PublishException pe && !pe.IsReturn) return new AmqpError(0, "channel", x.Message);
            if (x is OperationInterruptedException oi && oi.ShutdownReason != null)
            {
                var closed = (conn == null || !conn.IsOpen || oi.ShutdownReason.ClassId == 10) ? "connection" : "channel";
                return new AmqpError(oi.ShutdownReason.ReplyCode, closed, oi.ShutdownReason.ReplyText);
            }
        }
        return e;
    }

    async Task<T> Run<T>(Func<Task<T>> fn)
    {
        try { return await fn(); }
        catch (Exception e)
        {
            await Task.Delay(50);
            var t = Translate(e, conn);
            if (t is AmqpError ae) { ch = null; confirm = false; if (ae.Closed == "connection") conn = null; throw ae; }
            throw;
        }
    }

    Task Run(Func<Task> fn) => Run<bool>(async () => { await fn(); return true; });

    public async Task Connect(string uri)
    {
        var f = new ConnectionFactory { Uri = new Uri(uri), AutomaticRecoveryEnabled = false, RequestedHeartbeat = TimeSpan.FromSeconds(10) };
        try { conn = await f.CreateConnectionAsync(); }
        catch (Exception e)
        {
            var t = Translate(e, null);
            if (t is AmqpError ae) throw new AmqpError(int.Parse(ae.Code), "connection", ae.Text);
            throw;
        }
        ch = null; confirm = false;
    }

    public async Task OpenChannel(bool withConfirms)
    {
        var old = ch;
        ch = null; confirm = false;
        if (old != null && old.IsOpen) { try { await old.CloseAsync(); } catch { } }
        ch = await Run(() => conn.CreateChannelAsync(new CreateChannelOptions(withConfirms, withConfirms)));
        confirm = withConfirms;
    }

    public async Task CloseChannel() { var c = ch; ch = null; confirm = false; await Run(() => c.CloseAsync()); }

    public async Task CloseConnection()
    {
        var c = conn; conn = null; ch = null; confirm = false;
        if (c != null && c.IsOpen) { try { await c.CloseAsync(); } catch { } }
    }

    public Task<(string, uint, uint)> DeclareQueue(string name, bool passive, bool durable, bool exclusive, bool autoDelete, IDictionary<string, object> args) =>
        Run(async () =>
        {
            var ok = passive ? await ch.QueueDeclarePassiveAsync(name)
                : await ch.QueueDeclareAsync(name, durable, exclusive, autoDelete, args == null ? null : new Dictionary<string, object>(args));
            return (ok.QueueName, ok.MessageCount, ok.ConsumerCount);
        });

    public Task<uint> DeleteQueue(string name, bool ifUnused, bool ifEmpty) => Run(() => ch.QueueDeleteAsync(name, ifUnused, ifEmpty));
    public Task<uint> PurgeQueue(string name) => Run(() => ch.QueuePurgeAsync(name));

    public Task DeclareExchange(string name, string type, bool passive, bool durable, bool autoDelete, IDictionary<string, object> args) =>
        Run(() => passive ? ch.ExchangeDeclarePassiveAsync(name)
            : ch.ExchangeDeclareAsync(name, type, durable, autoDelete, args == null ? null : new Dictionary<string, object>(args)));

    public Task DeleteExchange(string name) => Run(() => ch.ExchangeDeleteAsync(name));
    public Task BindQueue(string q, string e, string k, IDictionary<string, object> a) => Run(() => ch.QueueBindAsync(q, e, k, a == null ? null : new Dictionary<string, object>(a)));
    public Task UnbindQueue(string q, string e, string k, IDictionary<string, object> a) => Run(() => ch.QueueUnbindAsync(q, e, k, a == null ? null : new Dictionary<string, object>(a)));
    public Task BindExchange(string d, string s, string k) => Run(() => ch.ExchangeBindAsync(d, s, k));
    public Task UnbindExchange(string d, string s, string k) => Run(() => ch.ExchangeUnbindAsync(d, s, k));

    public async Task<PublishOutcome> Publish(string exchange, string key, bool mandatory, Props props, byte[] body)
    {
        var p = new BasicProperties { ContentType = props.ContentType };
        foreach (var kv in props.Fields)
        {
            switch (kv.Key)
            {
                case "contentEncoding": p.ContentEncoding = kv.Value; break;
                case "correlationId": p.CorrelationId = kv.Value; break;
                case "replyTo": p.ReplyTo = kv.Value; break;
                case "messageId": p.MessageId = kv.Value; break;
                case "timestamp": p.Timestamp = new AmqpTimestamp(long.Parse(kv.Value)); break;
                case "type": p.Type = kv.Value; break;
                case "appId": p.AppId = kv.Value; break;
                case "deliveryMode": p.DeliveryMode = (DeliveryModes)byte.Parse(kv.Value); break;
                case "priority": p.Priority = byte.Parse(kv.Value); break;
                case "expiration": p.Expiration = kv.Value; break;
                case "userId": p.UserId = kv.Value; break;
            }
        }
        if (props.Headers != null) p.Headers = props.Headers;
        var outcome = new PublishOutcome();
        try
        {
            await Run(async () => { await ch.BasicPublishAsync(exchange, key, mandatory, p, body); });
            outcome.Confirmed = confirm;
        }
        catch (PublishException e) when (e.IsReturn)
        {
            outcome.Confirmed = true;
            outcome.Returned = true;
            outcome.ReplyCode = e is PublishReturnException r ? r.ReplyCode : 312;
        }
        return outcome;
    }

    public Task<Message> Get(string queue, bool noAck) => Run(async () =>
    {
        var g = await ch.BasicGetAsync(queue, noAck);
        if (g == null) return null;
        var m = new Message { Tag = g.DeliveryTag, Redelivered = g.Redelivered, Exchange = g.Exchange, RoutingKey = g.RoutingKey, MessageCount = g.MessageCount, Body = g.Body.ToArray() };
        PropsCopy.Read(g.BasicProperties, m);
        return m;
    });

    public async Task<string> StartConsumer(string queue, bool noAck, Action<Message> received)
    {
        var c = ch;
        var consumer = new AsyncEventingBasicConsumer(c);
        consumer.ReceivedAsync += (s, ea) =>
        {
            var m = new Message { Tag = ea.DeliveryTag, Redelivered = ea.Redelivered, Exchange = ea.Exchange, RoutingKey = ea.RoutingKey, Body = ea.Body.ToArray() };
            PropsCopy.Read(ea.BasicProperties, m);
            received(m);
            return Task.CompletedTask;
        };
        return await Run(() => c.BasicConsumeAsync(queue, noAck, "", false, false, null, consumer));
    }

    public async Task CancelConsumer(string tag)
    {
        if (ch != null && ch.IsOpen) await Run(() => ch.BasicCancelAsync(tag));
    }

    public async Task<List<Message>> Collect(string queue, int count, TimeSpan timeout, bool noAck, IDictionary<string, object> args)
    {
        var c = ch;
        var got = new List<Message>();
        var signal = new SemaphoreSlim(0);
        var consumer = new AsyncEventingBasicConsumer(c);
        consumer.ReceivedAsync += (s, ea) =>
        {
            var m = new Message { Tag = ea.DeliveryTag, Redelivered = ea.Redelivered, Exchange = ea.Exchange, RoutingKey = ea.RoutingKey, Body = ea.Body.ToArray() };
            PropsCopy.Read(ea.BasicProperties, m);
            lock (got) got.Add(m);
            signal.Release();
            return Task.CompletedTask;
        };
        var tag = await Run(() => c.BasicConsumeAsync(queue, noAck, "", false, false,
            args == null || args.Count == 0 ? null : new Dictionary<string, object>(args), consumer));
        var deadline = DateTime.UtcNow + timeout;
        while (true)
        {
            lock (got) if (got.Count >= count) break;
            var left = deadline - DateTime.UtcNow;
            if (left <= TimeSpan.Zero || !c.IsOpen) break;
            await signal.WaitAsync(left < TimeSpan.FromMilliseconds(200) ? left : TimeSpan.FromMilliseconds(200));
        }
        if (c.IsOpen) await Run(() => c.BasicCancelAsync(tag));
        lock (got) return got.ToList();
    }

    public Task Ack(ulong tag, bool multiple) => Run(async () => await ch.BasicAckAsync(tag, multiple));
    public Task Nack(ulong tag, bool multiple, bool requeue) => Run(async () => await ch.BasicNackAsync(tag, multiple, requeue));
    public Task Reject(ulong tag, bool requeue) => Run(async () => await ch.BasicRejectAsync(tag, requeue));
    public Task Qos(ushort prefetch, bool global) => Run(() => ch.BasicQosAsync(0, prefetch, global));
    public async Task TxSelect()
    {
        await Run(() => ch.TxSelectAsync());
        lock (returned) returned.Clear();
        var selected = ch;
        selected.BasicReturnAsync += (s, ea) => { if (ch == selected) lock (returned) returned.Add(ea.ReplyCode); return Task.CompletedTask; };
    }

    public async Task<List<int>> TxCommit()
    {
        lock (returned) returned.Clear();
        await Run(() => ch.TxCommitAsync());
        // The events of a channel are dispatched one after the other: a synchronous call later, the return was handed over.
        await Run(() => ch.ExchangeDeclarePassiveAsync("amq.direct"));
        for (var i = 0; i < 20; i++) { lock (returned) if (returned.Count > 0) break; await Task.Delay(10); }
        lock (returned) return returned.ToList();
    }

    public Task TxRollback() => Run(() => ch.TxRollbackAsync());
}
#else
public sealed class Amqp : IAmqp
{
    IConnection conn;
    IModel ch;
    bool confirm;
    readonly List<int> returned = new List<int>();

    public string Version => typeof(IConnection).Assembly.GetName().Version.ToString();
    public bool ConnectionOpen => conn != null && conn.IsOpen;
    public bool ChannelOpen => ch != null && ch.IsOpen;
    public bool Confirm => confirm;

    public AmqpError ClosedChannelReason()
    {
        if (ch == null || ch.IsOpen) return null;
        var r = ch.CloseReason;
        ch = null;
        confirm = false;
        if (r == null) return new AmqpError(0, "channel", "the channel is closed");
        var closed = (conn == null || !conn.IsOpen || r.ClassId == 10) ? "connection" : "channel";
        if (closed == "connection") conn = null;
        return new AmqpError(r.ReplyCode, closed, r.ReplyText);
    }

    static Exception Translate(Exception e, IConnection conn)
    {
        for (var x = e; x != null; x = x.InnerException)
        {
            if (x is AmqpError) return x;
            if (x is AuthenticationFailureException) return new AmqpError(403, "connection", x.Message);
            if (x is OperationInterruptedException oi && oi.ShutdownReason != null)
            {
                var closed = (conn == null || !conn.IsOpen || oi.ShutdownReason.ClassId == 10) ? "connection" : "channel";
                return new AmqpError(oi.ShutdownReason.ReplyCode, closed, oi.ShutdownReason.ReplyText);
            }
        }
        return e;
    }

    Task<T> Run<T>(Func<T> fn)
    {
        try { return Task.FromResult(fn()); }
        catch (Exception e)
        {
            Thread.Sleep(50);
            var t = Translate(e, conn);
            if (t is AmqpError ae) { ch = null; confirm = false; if (ae.Closed == "connection") conn = null; throw ae; }
            throw;
        }
    }

    Task Run(Action fn) => Run<bool>(() => { fn(); return true; });

    public Task Connect(string uri)
    {
        var f = new ConnectionFactory { Uri = new Uri(uri), AutomaticRecoveryEnabled = false, RequestedHeartbeat = TimeSpan.FromSeconds(10) };
        try { conn = f.CreateConnection(); }
        catch (Exception e)
        {
            var t = Translate(e, null);
            if (t is AmqpError ae) throw new AmqpError(int.Parse(ae.Code), "connection", ae.Text);
            throw;
        }
        ch = null; confirm = false;
        return Task.CompletedTask;
    }

    public Task OpenChannel(bool withConfirms)
    {
        if (ch == null || !ch.IsOpen)
        {
            var created = Run(() => conn.CreateModel()).Result;
            created.BasicReturn += (s, ea) => { if (ch == created) lock (returned) returned.Add(ea.ReplyCode); };
            ch = created; confirm = false;
        }
        if (withConfirms && !confirm) { Run(() => ch.ConfirmSelect()); confirm = true; }
        return Task.CompletedTask;
    }

    public Task CloseChannel() { var c = ch; ch = null; confirm = false; return Run(() => c.Close()); }

    public Task CloseConnection()
    {
        var c = conn; conn = null; ch = null; confirm = false;
        if (c != null && c.IsOpen) { try { c.Close(); } catch { } }
        return Task.CompletedTask;
    }

    public Task<(string, uint, uint)> DeclareQueue(string name, bool passive, bool durable, bool exclusive, bool autoDelete, IDictionary<string, object> args) =>
        Run(() =>
        {
            var ok = passive ? ch.QueueDeclarePassive(name) : ch.QueueDeclare(name, durable, exclusive, autoDelete, args);
            return (ok.QueueName, ok.MessageCount, ok.ConsumerCount);
        });

    public Task<uint> DeleteQueue(string name, bool ifUnused, bool ifEmpty) => Run(() => ch.QueueDelete(name, ifUnused, ifEmpty));
    public Task<uint> PurgeQueue(string name) => Run(() => ch.QueuePurge(name));

    public Task DeclareExchange(string name, string type, bool passive, bool durable, bool autoDelete, IDictionary<string, object> args) =>
        Run(() => { if (passive) ch.ExchangeDeclarePassive(name); else ch.ExchangeDeclare(name, type, durable, autoDelete, args); });

    public Task DeleteExchange(string name) => Run(() => ch.ExchangeDelete(name));
    public Task BindQueue(string q, string e, string k, IDictionary<string, object> a) => Run(() => ch.QueueBind(q, e, k, a));
    public Task UnbindQueue(string q, string e, string k, IDictionary<string, object> a) => Run(() => ch.QueueUnbind(q, e, k, a));
    public Task BindExchange(string d, string s, string k) => Run(() => ch.ExchangeBind(d, s, k));
    public Task UnbindExchange(string d, string s, string k) => Run(() => ch.ExchangeUnbind(d, s, k));

    public Task<PublishOutcome> Publish(string exchange, string key, bool mandatory, Props props, byte[] body)
    {
        var p = ch.CreateBasicProperties();
        if (props.ContentType != null) p.ContentType = props.ContentType;
        foreach (var kv in props.Fields)
        {
            switch (kv.Key)
            {
                case "contentEncoding": p.ContentEncoding = kv.Value; break;
                case "correlationId": p.CorrelationId = kv.Value; break;
                case "replyTo": p.ReplyTo = kv.Value; break;
                case "messageId": p.MessageId = kv.Value; break;
                case "timestamp": p.Timestamp = new AmqpTimestamp(long.Parse(kv.Value)); break;
                case "type": p.Type = kv.Value; break;
                case "appId": p.AppId = kv.Value; break;
                case "deliveryMode": p.DeliveryMode = byte.Parse(kv.Value); break;
                case "priority": p.Priority = byte.Parse(kv.Value); break;
                case "expiration": p.Expiration = kv.Value; break;
                case "userId": p.UserId = kv.Value; break;
            }
        }
        if (props.Headers != null) p.Headers = props.Headers;
        int before;
        lock (returned) before = returned.Count;
        var outcome = new PublishOutcome();
        Run(() => ch.BasicPublish(exchange, key, mandatory, p, body));
        if (confirm) outcome.Confirmed = Run(() => ch.WaitForConfirms(TimeSpan.FromSeconds(20))).Result;
        lock (returned)
        {
            if (returned.Count > before) { outcome.Returned = true; outcome.ReplyCode = returned[returned.Count - 1]; }
        }
        return Task.FromResult(outcome);
    }

    public Task<Message> Get(string queue, bool noAck) => Run(() =>
    {
        var g = ch.BasicGet(queue, noAck);
        if (g == null) return null;
        var m = new Message { Tag = g.DeliveryTag, Redelivered = g.Redelivered, Exchange = g.Exchange, RoutingKey = g.RoutingKey, MessageCount = g.MessageCount, Body = g.Body.ToArray() };
        Read(g.BasicProperties, m);
        return m;
    });

    static void Read(IBasicProperties p, Message m)
    {
        m.ContentType = p.ContentType ?? "";
        if (p.IsContentEncodingPresent()) m.Props["contentEncoding"] = p.ContentEncoding;
        if (p.IsCorrelationIdPresent()) m.Props["correlationId"] = p.CorrelationId;
        if (p.IsReplyToPresent()) m.Props["replyTo"] = p.ReplyTo;
        if (p.IsMessageIdPresent()) m.Props["messageId"] = p.MessageId;
        if (p.IsTimestampPresent()) m.Props["timestamp"] = p.Timestamp.UnixTime;
        if (p.IsTypePresent()) m.Props["type"] = p.Type;
        if (p.IsAppIdPresent()) m.Props["appId"] = p.AppId;
        if (p.IsDeliveryModePresent()) m.Props["deliveryMode"] = (int)p.DeliveryMode;
        if (p.IsPriorityPresent()) m.Props["priority"] = (int)p.Priority;
        if (p.IsExpirationPresent()) m.Props["expiration"] = p.Expiration;
        if (p.IsUserIdPresent()) m.Props["userId"] = p.UserId;
        m.Headers = p.Headers == null ? null : new Dictionary<string, object>(p.Headers);
    }

    public Task<string> StartConsumer(string queue, bool noAck, Action<Message> received)
    {
        var c = ch;
        var consumer = new EventingBasicConsumer(c);
        consumer.Received += (s, ea) =>
        {
            var m = new Message { Tag = ea.DeliveryTag, Redelivered = ea.Redelivered, Exchange = ea.Exchange, RoutingKey = ea.RoutingKey, Body = ea.Body.ToArray() };
            Read(ea.BasicProperties, m);
            received(m);
        };
        return Run(() => c.BasicConsume(queue, noAck, "", false, false, null, consumer));
    }

    public Task CancelConsumer(string tag)
    {
        if (ch != null && ch.IsOpen) Run(() => ch.BasicCancel(tag));
        return Task.CompletedTask;
    }

    public Task<List<Message>> Collect(string queue, int count, TimeSpan timeout, bool noAck, IDictionary<string, object> args)
    {
        var c = ch;
        var got = new List<Message>();
        var signal = new SemaphoreSlim(0);
        var consumer = new EventingBasicConsumer(c);
        consumer.Received += (s, ea) =>
        {
            var m = new Message { Tag = ea.DeliveryTag, Redelivered = ea.Redelivered, Exchange = ea.Exchange, RoutingKey = ea.RoutingKey, Body = ea.Body.ToArray() };
            Read(ea.BasicProperties, m);
            lock (got) got.Add(m);
            signal.Release();
        };
        var tag = Run(() => c.BasicConsume(queue, noAck, "", false, false, args == null || args.Count == 0 ? null : args, consumer)).Result;
        var deadline = DateTime.UtcNow + timeout;
        while (true)
        {
            lock (got) if (got.Count >= count) break;
            var left = deadline - DateTime.UtcNow;
            if (left <= TimeSpan.Zero || !c.IsOpen) break;
            signal.Wait(left < TimeSpan.FromMilliseconds(200) ? left : TimeSpan.FromMilliseconds(200));
        }
        if (c.IsOpen) Run(() => c.BasicCancel(tag));
        lock (got) return Task.FromResult(got.ToList());
    }

    public Task Ack(ulong tag, bool multiple) => Run(() => ch.BasicAck(tag, multiple));
    public Task Nack(ulong tag, bool multiple, bool requeue) => Run(() => ch.BasicNack(tag, multiple, requeue));
    public Task Reject(ulong tag, bool requeue) => Run(() => ch.BasicReject(tag, requeue));
    public Task Qos(ushort prefetch, bool global) => Run(() => ch.BasicQos(0, prefetch, global));
    public Task TxSelect() => Run(() => ch.TxSelect());

    public async Task<List<int>> TxCommit()
    {
        lock (returned) returned.Clear();
        await Run(() => ch.TxCommit());
        lock (returned) return returned.ToList();
    }

    public Task TxRollback() => Run(() => ch.TxRollback());
}
#endif
