// connectors/go/examples/first-app/main.go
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

	// 1. Declare the queue: creates it, or leaves it as it is when it already exists.
	_, err = client.CreateOrUpdateTopic(ctx, &taba.TopicRequest{Name: "orders", Type: "queue"}, taba.RecreateNever)
	check(err)

	// 2. Publish a JSON message.
	published, err := client.PublishJSON(ctx, "orders", map[string]int{"order": 9001})
	check(err)
	fmt.Printf("published %s\n", published.ID)

	// 3. Consume, waiting up to 5 s for a message (long polling), and confirm each one (ack).
	messages, err := client.Consume(ctx, "orders", &taba.ConsumeOptions{WaitTime: taba.Int(5)})
	check(err)
	for _, message := range messages {
		fmt.Printf("received %s (delivery %d)\n", message.BodyText(), message.DeliveryCount)
		check(client.Ack(ctx, "orders", message))
		fmt.Println("confirmed")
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
