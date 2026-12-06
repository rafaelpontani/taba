package provider

import (
	"context"
	"fmt"
	"sort"

	"github.com/hashicorp/terraform-plugin-framework-validators/int64validator"
	"github.com/hashicorp/terraform-plugin-framework/attr"
	"github.com/hashicorp/terraform-plugin-framework/diag"
	"github.com/hashicorp/terraform-plugin-framework/path"
	"github.com/hashicorp/terraform-plugin-framework/resource"
	"github.com/hashicorp/terraform-plugin-framework/resource/schema"
	"github.com/hashicorp/terraform-plugin-framework/resource/schema/booldefault"
	"github.com/hashicorp/terraform-plugin-framework/resource/schema/int64planmodifier"
	"github.com/hashicorp/terraform-plugin-framework/resource/schema/planmodifier"
	"github.com/hashicorp/terraform-plugin-framework/resource/schema/stringplanmodifier"
	"github.com/hashicorp/terraform-plugin-framework/schema/validator"
	"github.com/hashicorp/terraform-plugin-framework/types"

	taba "github.com/rafaelpontani/taba/connectors/go"
)

var (
	_ resource.Resource                = (*streamResource)(nil)
	_ resource.ResourceWithConfigure   = (*streamResource)(nil)
	_ resource.ResourceWithImportState = (*streamResource)(nil)
)

func newStreamResource() resource.Resource { return &streamResource{} }

type streamResource struct {
	client         *taba.Client
	createOrUpdate bool
}

type streamModel struct {
	ID              types.String `tfsdk:"id"`
	Name            types.String `tfsdk:"name"`
	Partitions      types.Int64  `tfsdk:"partitions"`
	Tags            types.Map    `tfsdk:"tags"`
	TTL             types.Int64  `tfsdk:"ttl"`
	MaxBytes        types.Int64  `tfsdk:"max_bytes"`
	MaxMessageBytes types.Int64  `tfsdk:"max_message_bytes"`
	ForceDestroy    types.Bool   `tfsdk:"force_destroy"`
	CreateOrUpdate  types.Bool   `tfsdk:"create_or_update"`
	CreatedAt       types.String `tfsdk:"created_at"`
}

func (r *streamResource) Metadata(_ context.Context, req resource.MetadataRequest, resp *resource.MetadataResponse) {
	resp.TypeName = req.ProviderTypeName + "_stream"
}

func (r *streamResource) Schema(_ context.Context, _ resource.SchemaRequest, resp *resource.SchemaResponse) {
	resp.Schema = schema.Schema{
		MarkdownDescription: "A stream: a partitioned, replicated log in the style of Kafka (doc 53). A record is not removed when it is read; " +
			"each consumer group keeps its own offset. Unless `force_destroy` is `true`, the removal (`destroy`, or the replacement) is refused while the stream retains a record.",
		Attributes: map[string]schema.Attribute{
			"id": schema.StringAttribute{
				MarkdownDescription: "Identifier the server gave the stream.",
				Computed:            true,
				PlanModifiers:       []planmodifier.String{stringplanmodifier.UseStateForUnknown()},
			},
			"name": schema.StringAttribute{
				MarkdownDescription: "Name: 1 to 100 characters `A-Za-z0-9_-`, case-sensitive, not ending in `-dead-letter`. Changing it replaces the stream.",
				Required:            true,
				Validators:          []validator.String{topicNameValidator{}},
				PlanModifiers:       []planmodifier.String{stringplanmodifier.RequiresReplace()},
			},
			"partitions": schema.Int64Attribute{
				MarkdownDescription: "Number of partitions (1 to 1000). It only grows: fewer partitions would move the keys, so a smaller number is refused. Not set: the node default `stream.partitions.default` (1).",
				Optional:            true,
				Computed:            true,
				Validators:          []validator.Int64{int64validator.Between(1, 1000)},
				PlanModifiers:       []planmodifier.Int64{int64planmodifier.UseStateForUnknown(), partitionsOnlyGrow{}},
			},
			"tags": tagsAttribute(),
			"ttl": schema.Int64Attribute{
				MarkdownDescription: "Seconds a record is kept; a whole segment goes when its newest record is older. Not set: the node default `retention.ttl.default`.",
				Optional:            true,
				Validators:          []validator.Int64{int64validator.AtLeast(1)},
			},
			"max_bytes": schema.Int64Attribute{
				MarkdownDescription: "Bytes kept per partition; the oldest segments go above it. Not set: no limit.",
				Optional:            true,
				Validators:          []validator.Int64{int64validator.AtLeast(1)},
			},
			"max_message_bytes": schema.Int64Attribute{
				MarkdownDescription: "Maximum size of a record of the JSON API, in bytes. Not set: the node default.",
				Optional:            true,
				Validators:          []validator.Int64{int64validator.AtLeast(1)},
			},
			"force_destroy": schema.BoolAttribute{
				MarkdownDescription: "Remove the stream even when it retains records (they are lost). With `false`, the removal is refused while a partition retains a record. It is read from the state, so set it to `true` and apply before a `destroy` or a replacement. Default: `false`.",
				Optional:            true,
				Computed:            true,
				Default:             booldefault.StaticBool(false),
			},
			"create_or_update": createOrUpdateAttribute("When creating, take over a topic with this name that already exists instead of failing: it gets the declared configuration (what is not declared goes back to the node default). A topic of another type is recreated as a stream only if it holds no message; otherwise nothing changes and the creation fails."),
			"created_at": schema.StringAttribute{
				MarkdownDescription: "Creation date (RFC 3339).",
				Computed:            true,
				PlanModifiers:       []planmodifier.String{stringplanmodifier.UseStateForUnknown()},
			},
		},
	}
}

func (r *streamResource) Configure(_ context.Context, req resource.ConfigureRequest, resp *resource.ConfigureResponse) {
	r.client, r.createOrUpdate = configureResource(req, resp)
}

func (r *streamResource) Create(ctx context.Context, req resource.CreateRequest, resp *resource.CreateResponse) {
	var plan streamModel
	resp.Diagnostics.Append(req.Plan.Get(ctx, &plan)...)
	if resp.Diagnostics.HasError() {
		return
	}
	created, diags := createStream(ctx, r.client, plan, wantsCreateOrUpdate(plan.CreateOrUpdate, r.createOrUpdate))
	resp.Diagnostics.Append(diags...)
	if resp.Diagnostics.HasError() {
		return
	}
	resp.Diagnostics.Append(resp.State.Set(ctx, created)...)
}

func (r *streamResource) Read(ctx context.Context, req resource.ReadRequest, resp *resource.ReadResponse) {
	var state streamModel
	resp.Diagnostics.Append(req.State.Get(ctx, &state)...)
	if resp.Diagnostics.HasError() {
		return
	}
	var diags diag.Diagnostics
	t, found := readTopic(ctx, r.client, state.Name.ValueString(), "stream", "taba_queue or taba_distributor", &diags)
	resp.Diagnostics.Append(diags...)
	if resp.Diagnostics.HasError() {
		return
	}
	if !found {
		resp.State.RemoveResource(ctx)
		return
	}
	resp.Diagnostics.Append(resp.State.Set(ctx, streamFromTopic(t, state))...)
}

func (r *streamResource) Update(ctx context.Context, req resource.UpdateRequest, resp *resource.UpdateResponse) {
	var plan streamModel
	resp.Diagnostics.Append(req.Plan.Get(ctx, &plan)...)
	if resp.Diagnostics.HasError() {
		return
	}
	updated, diags := updateStream(ctx, r.client, plan)
	resp.Diagnostics.Append(diags...)
	if resp.Diagnostics.HasError() {
		return
	}
	resp.Diagnostics.Append(resp.State.Set(ctx, updated)...)
}

func (r *streamResource) Delete(ctx context.Context, req resource.DeleteRequest, resp *resource.DeleteResponse) {
	var state streamModel
	resp.Diagnostics.Append(req.State.Get(ctx, &state)...)
	if resp.Diagnostics.HasError() {
		return
	}
	resp.Diagnostics.Append(deleteTopic(ctx, r.client, "stream", state.Name.ValueString(), state.ForceDestroy.ValueBool())...)
}

// ImportState takes the stream name: terraform import taba_stream.events events.
func (r *streamResource) ImportState(ctx context.Context, req resource.ImportStateRequest, resp *resource.ImportStateResponse) {
	resource.ImportStatePassthroughID(ctx, path.Root("name"), req, resp)
}

// partitionsOnlyGrow refuses a plan with fewer partitions than the state: the server would refuse it too, and a
// replacement would lose the records.
type partitionsOnlyGrow struct{}

func (partitionsOnlyGrow) Description(context.Context) string {
	return "The number of partitions only grows."
}

func (m partitionsOnlyGrow) MarkdownDescription(ctx context.Context) string {
	return m.Description(ctx)
}

func (partitionsOnlyGrow) PlanModifyInt64(_ context.Context, req planmodifier.Int64Request, resp *planmodifier.Int64Response) {
	if req.StateValue.IsNull() || req.StateValue.IsUnknown() || req.PlanValue.IsNull() || req.PlanValue.IsUnknown() {
		return
	}
	if req.PlanValue.ValueInt64() < req.StateValue.ValueInt64() {
		resp.Diagnostics.AddAttributeError(req.Path, "The partitions of a stream only grow",
			fmt.Sprintf("The stream has %d partitions; fewer would move the keys to other partitions. Keep %d or more.", req.StateValue.ValueInt64(), req.StateValue.ValueInt64()))
	}
}

// -- the calls ------------------------------------------------------------------------------------------------------

// streamRequest is the body of POST and PUT /topics for the declared stream. What is not declared stays out, so the
// server applies its default; the partitions are always sent once known (the PUT would take them back to the default).
func streamRequest(m streamModel) *taba.TopicRequest {
	return &taba.TopicRequest{
		Name:            m.Name.ValueString(),
		Type:            "stream",
		Tags:            stringMap(m.Tags),
		TTL:             intPointer(m.TTL),
		MaxMessageBytes: intPointer(m.MaxMessageBytes),
		Partitions:      intPointer(m.Partitions),
		MaxBytes:        intPointer(m.MaxBytes),
	}
}

// streamFromTopic is the state of the stream as the server returned it; force_destroy and create_or_update come from prior.
func streamFromTopic(t *taba.Topic, prior streamModel) streamModel {
	m := streamModel{
		ID:              types.StringValue(t.ID),
		Name:            types.StringValue(t.Name),
		Partitions:      int64Value(t.Partitions),
		Tags:            mapValue(t.Tags),
		TTL:             int64Value(t.TTL),
		MaxBytes:        int64Value(t.MaxBytes),
		MaxMessageBytes: int64Value(t.MaxMessageBytes),
		ForceDestroy:    prior.ForceDestroy,
		CreateOrUpdate:  knownOrNull(prior.CreateOrUpdate),
		CreatedAt:       stringOrNull(t.CreatedAt),
	}
	if m.ForceDestroy.IsNull() || m.ForceDestroy.IsUnknown() {
		m.ForceDestroy = types.BoolValue(false)
	}
	return m
}

// streamDifferences lists the declared fields the topic does not have, sorted.
func streamDifferences(m streamModel, t *taba.Topic) []string {
	if t.Type != "stream" {
		return []string{"type (it is a " + t.Type + ")"}
	}
	got := streamFromTopic(t, m)
	var diffs []string
	check := func(name string, want, have attr.Value) {
		if !want.IsUnknown() && !want.IsNull() && !want.Equal(have) {
			diffs = append(diffs, name)
		}
	}
	check("partitions", m.Partitions, got.Partitions)
	check("tags", m.Tags, got.Tags)
	check("ttl", m.TTL, got.TTL)
	check("max_bytes", m.MaxBytes, got.MaxBytes)
	check("max_message_bytes", m.MaxMessageBytes, got.MaxMessageBytes)
	sort.Strings(diffs)
	return diffs
}

// createStream is POST /topics (or the PUT of adoptTopic with create_or_update), with the same recovery after a 503
// as createQueue.
func createStream(ctx context.Context, c *taba.Client, plan streamModel, createOrUpdate bool) (streamModel, diag.Diagnostics) {
	var diags diag.Diagnostics
	name := plan.Name.ValueString()
	if createOrUpdate {
		t, ok := adoptTopic(ctx, c, "stream", streamRequest(plan), &diags)
		if !ok {
			return plan, diags
		}
		return streamFromTopic(t, plan), diags
	}
	t, err := c.CreateTopic(ctx, streamRequest(plan))
	if err != nil {
		if errorCode(err) == "topic.already-exists" {
			diags.AddError("The stream already exists", alreadyExistsHint(name))
			return plan, diags
		}
		apiError(&diags, fmt.Sprintf("Creating the stream %q", name), err)
		return plan, diags
	}
	if diffs := streamDifferences(plan, t); len(diffs) > 0 {
		diags.AddError("The stream already exists with another configuration",
			fmt.Sprintf("The creation of %q was interrupted (503) and, on the retry, the topic already existed with other values for %v: someone else created it at the same time. Nothing was changed. Import it to manage it here: terraform import <address> %s.", name, diffs, name))
		return plan, diags
	}
	return streamFromTopic(t, plan), diags
}

// updateStream is PUT /topics/{name} with the whole declared state (see updateQueue).
func updateStream(ctx context.Context, c *taba.Client, plan streamModel) (streamModel, diag.Diagnostics) {
	var diags diag.Diagnostics
	name := plan.Name.ValueString()
	put, err := c.CreateOrUpdateTopic(ctx, streamRequest(plan), taba.RecreateNever)
	if err != nil {
		apiError(&diags, fmt.Sprintf("Updating the stream %q", name), err)
		return plan, diags
	}
	if put.Outcome != taba.TopicUpdated {
		diags.AddWarning("The stream was created again",
			fmt.Sprintf("The stream %q no longer existed when it was updated (someone removed it after the last read), so it was created again, empty, with a new id.", name))
	}
	return streamFromTopic(&put.Topic, plan), diags
}
