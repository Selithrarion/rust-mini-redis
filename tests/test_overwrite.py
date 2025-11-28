import socket
import time

def send_command(sock, cmd_array):
    request = f"*{len(cmd_array)}\r\n".encode()
    for arg in cmd_array:
        arg_bytes = arg.encode()
        request += f"${len(arg_bytes)}\r\n".encode()
        request += arg_bytes
        request += b"\r\n"

    print(f"-> Sending: {request!r}")
    sock.sendall(request)
    response = sock.recv(1024)
    print(f"<- Received: {response!r}")
    return response


s = socket.create_connection(('127.0.0.1', 6379))

print("\n--- Overwrite Test ---")
send_command(s, ["SET", "city", "Test1"])

send_command(s, ["SET", "city", "Test2"])

send_command(s, ["GET", "city"])