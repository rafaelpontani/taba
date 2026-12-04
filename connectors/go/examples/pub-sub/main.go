// connectors/go/examples/pub-sub/main.go
package main

import (
	"context"
	"fmt"
	"log"
	"os"

	taba "github.com/rafaelpontani/taba/connectors/go"
)

func main() {
	ctx := context.Background()
	client, err := taba.NewClient(taba.Config{BaseURL: env("TABA_URL", "http://localhost:8080"), Token: os.Getenv("TABA_TOKEN")})
	check(err)

	// One queue per system that wants the events, and a distributor that copies to every queue named "events-...".
	for _, topic := range []*taba.TopicRequest{
		{Name: "events-billing", Type: "queue"},
		{Name: "events-shipping", Type: "queue"},
		{Name: "events", Type: "distributor", Prefixes: []string{"events-"}},
	} {
		_, err = client.CreateOrUpdateTopic(ctx, topic, taba.RecreateNever)
		check(err)
	}

	published, err := client.PublishJSON(ctx, "events", map[string]interface{}{"event": "order-created", "order": 9001})
	check(err)
	fmt.Printf("copied to %d queues\n", *published.Matched)

	for _, queue := range []string{"events-billing", "events-shipping"} {
		messages, err := client.Consume(ctx, queue, &taba.ConsumeOptions{WaitTime: taba.Int(5)})
		check(err)
		for _, message := range messages {
			fmt.Printf("%s got %s\n", queue, message.BodyText())
			check(client.Ack(ctx, queue, message))
		}
	}
}

func env(name, fallback string) string {
	if value := os.Getenv(name); value != "" {
		return value
	}
	return fallback
}

func check(err error) {
	if err != nil {
		log.Fatal(err)
	}
}
