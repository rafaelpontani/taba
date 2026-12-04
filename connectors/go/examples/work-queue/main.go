// connectors/go/examples/work-queue/main.go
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

	// A queue whose messages go to its dead-letter queue after 3 deliveries without an ack.
	_, err = client.CreateOrUpdateTopic(ctx, &taba.TopicRequest{Name: "jobs", Type: "queue", MaxDeliveries: taba.Int(3)}, taba.RecreateNever)
	check(err)
	for _, job := range []string{"job-1", "job-2", "job-3"} {
		_, err = client.PublishText(ctx, "jobs", job, nil)
		check(err)
	}

	done := 0
	for done < 3 {
		// Each message taken stays invisible to the other consumers for 2 s.
		options := &taba.ConsumeOptions{MaxMessages: taba.Int(10), WaitTime: taba.Int(5), VisibilityTimeout: taba.Int(2)}
		messages, err := client.Consume(ctx, "jobs", options)
		check(err)
		for _, message := range messages {
			if message.BodyText() == "job-2" && message.DeliveryCount == 1 {
				fmt.Println("job-2 failed, it will come back") // no ack: back in the queue when the 2 s are over
				continue
			}
			fmt.Printf("done %s (delivery %d)\n", message.BodyText(), message.DeliveryCount)
			check(client.Ack(ctx, "jobs", message))
			done++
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
