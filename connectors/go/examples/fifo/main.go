// connectors/go/examples/fifo/main.go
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

	_, err = client.CreateOrUpdateTopic(ctx, &taba.TopicRequest{Name: "payments", Type: "queue", Fifo: taba.Bool(true)}, taba.RecreateNever)
	check(err)

	// The order holds within a group; the deduplication id makes a repeated publication count once.
	for _, payment := range [][2]string{{"p1", "debit 10"}, {"p2", "credit 5"}, {"p3", "debit 3"}} {
		_, err = client.PublishText(ctx, "payments", payment[1], &taba.PublishOptions{GroupID: "customer-42", DeduplicationID: payment[0]})
		check(err)
	}
	again, err := client.PublishText(ctx, "payments", "debit 10", &taba.PublishOptions{GroupID: "customer-42", DeduplicationID: "p1"})
	check(err)
	if again.Duplicate != nil && *again.Duplicate {
		fmt.Println("the repeated publication was recognized as a duplicate")
	}

	received := 0
	for received < 3 {
		messages, err := client.Consume(ctx, "payments", &taba.ConsumeOptions{MaxMessages: taba.Int(10), WaitTime: taba.Int(5)})
		check(err)
		for _, message := range messages {
			fmt.Printf("received %s\n", message.BodyText())
			check(client.Ack(ctx, "payments", message)) // the next one of the group is only delivered after this ack
			received++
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
