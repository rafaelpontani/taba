// connectors/go/examples/batches/main.go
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

	_, err = client.CreateOrUpdateTopic(ctx, &taba.TopicRequest{Name: "readings", Type: "queue"}, taba.RecreateNever)
	check(err)

	// Ten messages in one request; each item has its own result.
	var batch []taba.BatchMessage
	for i := 1; i <= 10; i++ {
		batch = append(batch, taba.BatchMessage{Body: []byte(fmt.Sprintf("reading-%d", i)), ContentType: "text/plain; charset=utf-8"})
	}
	results, err := client.PublishBatch(ctx, "readings", batch)
	check(err)
	fmt.Printf("published %d messages in one call\n", countOK(results))

	confirmed := 0
	for confirmed < 10 {
		messages, err := client.Consume(ctx, "readings", &taba.ConsumeOptions{MaxMessages: taba.Int(10), WaitTime: taba.Int(5)})
		check(err)
		if len(messages) == 0 {
			continue
		}
		acks, err := client.AckBatch(ctx, "readings", messages) // one request for all of them
		check(err)
		confirmed += countOK(acks)
		fmt.Printf("confirmed %d in one call\n", len(messages))
	}
	fmt.Printf("all %d confirmed\n", confirmed)
}

func countOK(results []taba.BatchResult) int {
	n := 0
	for _, r := range results {
		if r.OK() {
			n++
		}
	}
	return n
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
