# A stream of 6 partitions that keeps each record for 7 days and at most 10 GiB per partition. Records of one key
# (the groupId) keep their order inside their partition; each consumer group reads them on its own.
resource "taba_stream" "events" {
  name       = "events"
  partitions = 6
  ttl        = 604800
  max_bytes  = 10737418240
}
