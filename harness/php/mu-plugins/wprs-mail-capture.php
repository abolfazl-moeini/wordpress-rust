<?php
/*
 * Test oracle only. Never included in the Rust product.
 *
 * Owner-approved 2026-11-18: harness-only mail capture. The reference never
 * sends mail. wp_mail() runs unchanged up to PHPMailer::send(); this subclass
 * builds the message exactly as PHPMailer's SMTP mailer would (CRLF line
 * endings, To and Subject in the header, no Bcc header) and, instead of
 * connecting, appends the envelope and message to mail-reference.jsonl in
 * this instance's scratch directory. The Rust target's `log` transport
 * writes the same JSON lines, so the harness compares recipients, subject,
 * body and headers.
 */

add_filter(
	'pre_wp_mail',
	static function ( $return ) {
		global $phpmailer;
		if ( isset( $phpmailer->wprs_capture ) ) {
			return $return;
		}
		require_once ABSPATH . WPINC . '/PHPMailer/PHPMailer.php';
		require_once ABSPATH . WPINC . '/PHPMailer/SMTP.php';
		require_once ABSPATH . WPINC . '/PHPMailer/Exception.php';
		require_once ABSPATH . WPINC . '/class-wp-phpmailer.php';
		// Mirror wp_mail()'s own construction of the global.
		$phpmailer = new class( true ) extends WP_PHPMailer {
			public $wprs_capture = true;

			public function preSend() {
				// Build the message as the SMTP mailer does. wp_mail() calls
				// isMail() just before send(), so switch here.
				$this->Mailer = 'smtp';
				return parent::preSend();
			}

			public function postSend() {
				$recipients = array();
				foreach ( array_merge( $this->to, $this->cc, $this->bcc ) as $address ) {
					$recipients[] = $address[0];
				}
				$message = static::stripTrailingWSP( $this->MIMEHeader ) . static::$LE . static::$LE . $this->MIMEBody;
				$entry   = array(
					'from' => '' === $this->Sender ? $this->From : $this->Sender,
					'to'   => $recipients,
				);
				if ( mb_check_encoding( $message, 'UTF-8' ) ) {
					$entry['message'] = $message;
				} else {
					$entry['message_base64'] = base64_encode( $message );
				}
				$line = json_encode( $entry, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE ) . "\n";
				file_put_contents( dirname( ABSPATH ) . '/mail-reference.jsonl', $line, FILE_APPEND | LOCK_EX );
				return true;
			}
		};
		$phpmailer::$validator = static function ( $email ) {
			return (bool) is_email( $email );
		};
		return $return;
	},
	PHP_INT_MIN
);
