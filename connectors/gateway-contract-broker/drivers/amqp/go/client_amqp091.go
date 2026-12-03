//go:build !streadway

package main

// The client of this variant (github.com/rabbitmq/amqp091-go). amqp091-go is the maintained successor of streadway/amqp, with the same API, so
// the driver is written once against these names.
import amqp "github.com/rabbitmq/amqp091-go"

type (
	Connection   = amqp.Connection
	Channel      = amqp.Channel
	Table        = amqp.Table
	Publishing   = amqp.Publishing
	Delivery     = amqp.Delivery
	AmqpErr      = amqp.Error
	Confirmation = amqp.Confirmation
	Return       = amqp.Return
	Decimal      = amqp.Decimal
)

var (
	errVhost       = amqp.ErrVhost
	errCredentials = amqp.ErrCredentials
)

func dial(uri string) (*Connection, error) {
	return amqp.DialConfig(uri, amqp.Config{Heartbeat: 10e9, Locale: "en_US"})
}
