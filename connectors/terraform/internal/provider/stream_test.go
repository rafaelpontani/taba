package provider

import (
	"context"
	"strings"
	"testing"

	"github.com/hashicorp/terraform-plugin-framework/attr"
	"github.com/hashicorp/terraform-plugin-framework/diag"
	"github.com/hashicorp/terraform-plugin-framework/path"
	"github.com/hashicorp/terraform-plugin-framework/resource/schema/planmodifier"
	"github.com/hashicorp/terraform-plugin-framework/types"

	taba "github.com/rafaelpontani/taba/connectors/go"
)

func streamJSON(name string, extra map[string]any) map[string]any {
	t := map[string]any{"id": "id-" + name, "name": name, "type": "stream", "createdAt": "2026-11-07T10:00:00Z", "tags": map[string]string{}, "partitions": 1}
	for k, v := range extra {
		t[k] = v
	}
	return t
}

func declaredStream(name string) streamModel {
	return streamModel{
		ID: types.StringUnknown(), Name: types.StringValue(name), Partitions: types.Int64Unknown(),
		Tags: types.MapValueMust(types.StringType, map[string]attr.Value{}),
		TTL:  types.Int64Null(), MaxBytes: types.Int64Null(), MaxMessageBytes: types.Int64Null(),
		ForceDestroy: types.BoolValue(false), CreatedAt: types.StringUnknown(),
	}
}

// UC: UC-IAC-036
func TestAStreamIsCreatedWithItsPartitionsAndUpdatedByPut(t *testing.T) {
	f, c := newFakeServer(t,
		ok(201, streamJSON("events", map[string]any{"partitions": 6, "maxBytes": 1000})),
		ok(200, streamJSON("events", map[string]any{"partitions": 8})))
	m := declaredStream("events")
	m.Partitions = types.Int64Value(6)
	m.MaxBytes = types.Int64Value(1000)
	got, diags := createStream(ctxb, c, m, false)
	if diags.HasError() {
		t.Fatal(diags)
	}
	assertJSON(t, `{"name":"events","type":"stream","partitions":6,"maxBytes":1000}`, f.all()[0].Body, "POST")
	assertEqual(t, int64(6), got.Partitions.ValueInt64(), "partitions")
	assertEqual(t, "id-events", got.ID.ValueString(), "id")

	m.Partitions = types.Int64Value(8)
	m.MaxBytes = types.Int64Null()
	got, diags = updateStream(ctxb, c, m)
	if diags.HasError() {
		t.Fatal(diags)
	}
	r := f.all()[1]
	assertEqual(t, "PUT /topics/events", r.Method+" "+r.Path, "update route")
	assertJSON(t, `{"type":"stream","partitions":8}`, r.Body, "what is left out goes back to the default")
	assertEqual(t, true, got.MaxBytes.IsNull(), "no max_bytes")

	// Not declared: the server's default number of partitions fills the state.
	f, c = newFakeServer(t, ok(201, streamJSON("logs", nil)))
	got, _ = createStream(ctxb, c, declaredStream("logs"), false)
	assertJSON(t, `{"name":"logs","type":"stream"}`, f.all()[0].Body, "nothing declared")
	assertEqual(t, int64(1), got.Partitions.ValueInt64(), "the default partitions")
}

// UC: UC-IAC-036
func TestTheStreamPartitionsOnlyGrowInThePlan(t *testing.T) {
	check := func(state, plan int64) bool {
		req := planmodifier.Int64Request{Path: path.Root("partitions"), StateValue: types.Int64Value(state), PlanValue: types.Int64Value(plan)}
		resp := &planmodifier.Int64Response{PlanValue: req.PlanValue}
		partitionsOnlyGrow{}.PlanModifyInt64(context.Background(), req, resp)
		return resp.Diagnostics.HasError()
	}
	assertEqual(t, true, check(6, 3), "fewer partitions are refused")
	assertEqual(t, false, check(6, 6), "the same")
	assertEqual(t, false, check(6, 12), "more")
}

// UC: UC-IAC-036
func TestReadingAQueueAsAStreamIsAnErrorAndAStreamWithRecordsIsKept(t *testing.T) {
	_, c := newFakeServer(t, ok(200, queueJSON("orders", nil)))
	var diags = readStreamDiags(c, "orders")
	if !diags.HasError() || !strings.Contains(diags.Errors()[0].Detail(), "taba_queue") {
		t.Fatalf("a queue was read as a stream: %v", diags)
	}
	_, c = newFakeServer(t, answer{status: 409, body: `{"code":"topic.not-empty","message":"x","details":[{"field":"messages","code":"topic.not-empty","message":"The stream retains 4 records; nothing was changed."}]}`})
	d := deleteTopic(ctxb, c, "stream", "events", false)
	if !d.HasError() || !strings.Contains(d.Errors()[0].Detail(), "retains 4 records") {
		t.Fatalf("a stream with records was removed: %v", d)
	}
}

func readStreamDiags(c *taba.Client, name string) diag.Diagnostics {
	var diags diag.Diagnostics
	readTopic(ctxb, c, name, "stream", "taba_queue or taba_distributor", &diags)
	return diags
}
