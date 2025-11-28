import socket
import threading
import time

def send_command(sock, cmd_array):
    request = f"*{len(cmd_array)}\r\n".encode()
    for arg in cmd_array:
        arg_bytes = arg.encode()
        request += f"${len(arg_bytes)}\r\n".encode()
        request += arg_bytes
        request += b"\r\n"
    sock.sendall(request)
    return sock.recv(1024)

def client_task(client_id):
    print(f"Client {client_id}: starting")
    try:
        s = socket.create_connection(('127.0.0.1', 6379))
        key = f"key-{client_id}"
        value = f"value-from-client-{client_id}"

        send_command(s, ["SET", key, value])

        response = send_command(s, ["GET", key])
        print(f"Client {client_id}: GET {key} -> {response!r}")
        s.close()
    except Exception as e:
        print(f"Client {client_id}: Error - {e}")

print("\n--- Concurrency Test ---")
threads = [threading.Thread(target=client_task, args=(i,)) for i in range(10)]
[t.start() for t in threads]
[t.join() for t in threads]
print("--- Concurrency Test Finished ---")